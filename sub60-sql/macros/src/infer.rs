use core::ops::ControlFlow;
use std::collections::HashMap;

use sqlparser::ast::{self, Spanned, Visit};
use sqlparser::dialect::SQLiteDialect;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::{Location, Span};

/// Parses a single statement and infers the types of its binds and of its
/// output columns.
///
/// The binds are the placeholders `?1`, `?2` and so on in `sql`.
pub(crate) fn infer(sql: &str) -> Result<Inference, ParserError> {
    // TODO: don't hardcode SQLite, the dialect should pick the parser.
    let [statement] = Parser::parse_sql(&SQLiteDialect {}, sql)?
        .try_into()
        .map_err(|_| {
            ParserError::ParserError("expected a single statement".to_owned())
        })?;

    let mut inference = Inference {
        reads_only: reads_only(&statement),
        ..Inference::default()
    };

    if let ast::Statement::Query(query) = &statement {
        let (scope, outputs) = inference.query_with_scope(query, None);
        inference.outputs = outputs;

        // We require a whole SELECT item because a projection can expand to
        // several columns. Inside a function call those columns would become
        // separate arguments.
        if let Some(scope) = scope
            && let ast::SetExpr::Select(select) = &*query.body
        {
            inference.sources = scope.tables;
            for item in &select.projection {
                if let ast::SelectItem::UnnamedExpr(expr) = item
                    && let Some(index) = placeholder(expr)
                {
                    inference.projection_slots.push(index);
                }
            }
        }
    } else {
        inference.outputs = inference.statement(&statement);
    }

    Ok(inference)
}

/// Infers the types of the output columns of a query.
pub(crate) fn infer_query(query: &ast::Query) -> Inference {
    let mut inference = Inference::default();
    inference.outputs = inference.query(query, None);
    inference
}

/// What the macro learns about a statement from its SQL.
#[derive(Default)]
pub(crate) struct Inference {
    /// The terms whose types the binds take, keyed by the zero-based index of
    /// the bind.
    pub(crate) binds: HashMap<usize, Term>,
    /// The columns of the schema's tables that the statement refers to.
    pub(crate) columns: Vec<Column>,
    /// The indices of the binds that can hold a projection.
    pub(crate) projection_slots: Vec<usize>,
    sources: Vec<(String, Source)>,
    /// The number of values in each row of an `INSERT` without a column list.
    pub(crate) column_counts: Vec<ColumnCount>,
    /// The locations of the columns in `columns` that the statement writes.
    pub(crate) writes: Vec<Location>,
    pub(crate) comparisons: Vec<Comparison>,
    /// The arithmetic operations of the statement. The expansion builds their
    /// types to check that their operands are numbers.
    pub(crate) operations: Vec<Term>,
    /// The references that the macro rejects, and the reason for each.
    pub(crate) errors: Vec<(Location, &'static str)>,
    /// The statement's output columns, if the macro knows them.
    pub(crate) outputs: Option<Vec<Output>>,
    /// Whether the statement only reads the database.
    pub(crate) reads_only: bool,
    /// The CTEs whose body is a bind.
    pub(crate) bound_ctes: Vec<BoundCte>,
    /// The names of the statement's CTEs and their locations.
    pub(crate) cte_names: Vec<(String, Location)>,
    /// The terms of the scalar subqueries walked so far, keyed by their span.
    subqueries: HashMap<Span, Term>,
    /// The common table expressions in scope and their columns, if the macro
    /// knows them. A recursive one has no columns while its own body is
    /// walked.
    ctes: Vec<(String, Option<Vec<Output>>)>,
}

/// A column of a table in the schema.
#[derive(Clone)]
pub(crate) struct Column {
    pub(crate) table: String,
    pub(crate) column: String,
    /// The location of the column's name in the SQL.
    pub(crate) location: Location,
}

/// The number of values in a row of an `INSERT` without a column list.
pub(crate) struct ColumnCount {
    pub(crate) table: String,
    /// The location of the table's name in the SQL.
    pub(crate) table_location: Location,
    pub(crate) count: usize,
    /// The location of the row's values in the SQL.
    pub(crate) location: Location,
}

/// Two terms that a statement compares, or assigns one to the other.
pub(crate) struct Comparison {
    pub(crate) left: Term,
    pub(crate) right: Term,
    /// The location of the left term in the SQL.
    pub(crate) location: Location,
}

/// A CTE whose body is a bind.
pub(crate) struct BoundCte {
    /// The zero-based index of the bind.
    pub(crate) bind: usize,
    /// The number of columns that the CTE names.
    pub(crate) num_columns: usize,
    /// The location of the CTE's name in the SQL.
    pub(crate) location: Location,
}

/// An output column of a statement.
#[derive(Clone)]
pub(crate) struct Output {
    /// The name that other queries refer to the column by.
    pub(crate) name: Option<String>,
    pub(crate) term: Term,
    /// The span of the column's item in the `SELECT` or `RETURNING` list.
    pub(crate) span: Span,
}

/// An expression of a statement, as far as its type goes.
#[derive(Clone)]
pub(crate) enum Term {
    /// A column of a table.
    Column(Column),
    /// The column that a value of an `INSERT` without a column list goes into.
    /// Both the row and the column are given by their zero-based index.
    Position { row: usize, index: usize, location: Location },
    /// A column of a query bound as the body of a CTE. Both the bind and the
    /// column are given by their zero-based index.
    BoundColumn { bind: usize, index: usize, location: Location },
    /// The bind with the given zero-based index.
    Bind(usize),
    /// A value whose type doesn't depend on anything else, like a literal.
    Primitive(Primitive),
    /// A call to a function.
    Function { name: String, args: Vec<Self>, location: Location },
    /// A `CAST` of a term to a primitive type.
    Cast { term: Box<Self>, to: Primitive },
    /// A comparison or a logical operation on two terms. Its value is a
    /// boolean, or NULL if either term is.
    Condition(Box<Self>, Box<Self>),
    /// An arithmetic operation on two numbers. Its value is NULL if either
    /// number is, and also on a division by zero when `divides` is true.
    Arithmetic {
        left: Box<Self>,
        right: Box<Self>,
        divides: bool,
        /// The span of the operation in the SQL.
        span: Span,
    },
    /// A concatenation of two terms with `||`. Its value is text, or NULL if
    /// either term is.
    Concatenation(Box<Self>, Box<Self>),
    /// A `CASE` that returns one of its branches, or NULL when no branch
    /// applies and it has no `ELSE`.
    Case {
        branches: Vec<Self>,
        otherwise: Option<Box<Self>>,
        location: Location,
    },
    /// A term that can be NULL even when the term inside isn't, like a scalar
    /// subquery that returns no row.
    Optional(Box<Self>),
    /// A `*`.
    Wildcard,
    /// An expression whose type the macro can't infer.
    Unknown,
}

/// One of the types of SQLite's values, or a boolean.
//
// TODO: These are SQLite's storage classes. Other dialects have more types,
// like timestamps.
#[derive(Clone, Copy)]
pub(crate) enum Primitive {
    Integer,
    Real,
    Text,
    Blob,
    Boolean,
}

/// What a reference to a column refers to.
enum Reference {
    /// A column of a table in the schema.
    Column(Column),
    /// A column of a subquery or of a common table expression.
    Derived(Term),
    /// A column of a table that an outer join can leave without a matching
    /// row, which makes the column NULL.
    Nullable(Box<Self>),
    /// A column of the `SELECT` list, or of a table whose columns the macro
    /// doesn't know.
    Untyped,
    /// A reference that the macro rejects. Its fields are the location of the
    /// wrong part and the reason.
    Error(Location, &'static str),
}

/// Where the rows of a table in a query come from.
#[derive(Clone)]
enum Source {
    /// The table of the schema with the given name.
    Schema(String),
    /// A subquery or a common table expression with the given columns.
    Derived(Vec<Output>),
    /// A table whose columns the macro doesn't know, like the result of a
    /// table-valued function other than `json_each` and `json_tree`.
    Untyped,
    /// A table that an outer join can leave without a matching row.
    Nullable(Box<Self>),
}

/// The tables that a part of a statement reads from.
struct Scope<'a> {
    /// Pairs of each table's name or alias in the statement and its source.
    tables: Vec<(String, Source)>,
    /// The aliases of the columns of the `SELECT` list.
    aliases: Vec<String>,
    /// The table of the row that `excluded` refers to in an upsert.
    excluded: Option<String>,
    outer: Option<&'a Self>,
}

impl Inference {
    pub(crate) fn projection_source(
        &self,
        alias: &str,
    ) -> Result<(&str, bool), &'static str> {
        let mut sources = self
            .sources
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case(alias));
        let Some((_, source)) = sources.next() else {
            return Err("unknown table alias");
        };
        if sources.next().is_some() {
            return Err("ambiguous table alias");
        }

        let nullable = matches!(source, Source::Nullable(_));
        let mut source = source;
        while let Source::Nullable(inner) = source {
            source = inner;
        }

        match source {
            Source::Schema(table) => Ok((table, nullable)),
            _ => Err("a projection must read a table in the schema"),
        }
    }

    /// Records that `value` is stored in the column `target`. Errors about the
    /// two point at `location`.
    #[expect(clippy::too_many_arguments)]
    fn assign(
        &mut self,
        target: Term,
        location: Location,
        value: &ast::Expr,
        scope: &Scope<'_>,
    ) {
        self.expr(value, scope);
        self.bind(value, &target);
        self.comparisons.push(Comparison {
            left: target,
            right: self.term(value, scope),
            location,
        });
    }

    /// Walks the assignments of an `UPDATE` or of an upsert to the columns of
    /// `table`.
    fn assignments(
        &mut self,
        assignments: &[ast::Assignment],
        table: &str,
        scope: &Scope<'_>,
    ) {
        for ast::Assignment { target, value } in assignments {
            if let ast::AssignmentTarget::ColumnName(name) = target
                && let Some(column) = column(table, name)
            {
                let location = column.location;
                self.assign(
                    Term::Column(column.clone()),
                    location,
                    value,
                    scope,
                );
                self.writes.push(location);
                self.columns.push(column);
            } else {
                self.expr(value, scope);
            }
        }
    }

    /// Records that the bind in `expr`, if `expr` is one, takes the type of
    /// `term`.
    fn bind(&mut self, expr: &ast::Expr, term: &Term) {
        if let Some(index) = placeholder(expr)
            && !matches!(term, Term::Unknown | Term::Wildcard)
        {
            self.binds.entry(index).or_insert_with(|| term.clone());
        }
    }

    /// Records a CTE whose body is the bind at `bind` and returns the CTE's
    /// columns.
    fn bound_cte(
        &mut self,
        bind: usize,
        alias: &ast::TableAlias,
    ) -> Option<Vec<Output>> {
        let location = alias.name.span.start;

        if alias.columns.is_empty() {
            self.errors.push((
                location,
                "name the columns of the bound statement after the CTE's \
                 name, like `users (id, name)`",
            ));
            return None;
        }

        self.bound_ctes.push(BoundCte {
            bind,
            num_columns: alias.columns.len(),
            location,
        });

        let columns = alias
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| Output {
                name: Some(column.name.value.clone()),
                term: Term::BoundColumn {
                    bind,
                    index,
                    location: column.name.span.start,
                },
                span: column.name.span,
            })
            .collect();

        Some(columns)
    }

    /// Checks that a row of `count` values has one value per column that an
    /// `INSERT` into `table` lists, or one per column of `table` if the
    /// `INSERT` lists none.
    #[expect(clippy::too_many_arguments)]
    fn count_values(
        &mut self,
        table: &str,
        table_location: Location,
        columns: &[Column],
        count: usize,
        location: Location,
    ) {
        if columns.is_empty() {
            self.column_counts.push(ColumnCount {
                table: table.to_owned(),
                table_location,
                count,
                location,
            });
        } else if count != columns.len() {
            self.errors.push((
                location,
                "this gives a different number of values than the `INSERT` \
                 lists columns",
            ));
        }
    }

    /// Records that `left` and `right` are compared.
    fn compare(
        &mut self,
        left: &ast::Expr,
        right: &ast::Expr,
        scope: &Scope<'_>,
    ) {
        let (left_term, right_term) =
            (self.term(left, scope), self.term(right, scope));
        self.bind(left, &right_term);
        self.bind(right, &left_term);
        self.comparisons.push(Comparison {
            left: left_term,
            right: right_term,
            location: left.span().start,
        });
    }

    fn delete(&mut self, delete: &ast::Delete) -> Vec<Output> {
        let (ast::FromTable::WithFromKeyword(tables)
        | ast::FromTable::WithoutKeyword(tables)) = &delete.from;

        let mut scope = Scope::new(None);

        for table in tables {
            self.tables(table, &mut scope.tables, None);
        }

        if let Some(selection) = &delete.selection {
            self.expr(selection, &scope);
        }

        let returning = delete.returning.as_deref().unwrap_or(&[]);
        self.projection(returning, &scope);
        self.outputs_of(returning, &scope)
    }

    #[expect(clippy::too_many_lines)]
    fn expr(&mut self, expr: &ast::Expr, scope: &Scope<'_>) {
        if let Some(mut reference) = resolve(expr, scope) {
            while let Reference::Nullable(inner) = reference {
                reference = *inner;
            }
            match reference {
                Reference::Column(column) => self.columns.push(column),
                // The subquery or the CTE already checked its columns.
                Reference::Derived(_)
                | Reference::Untyped
                | Reference::Nullable(_) => {},
                Reference::Error(location, message) => {
                    self.errors.push((location, message));
                },
            }
            return;
        }

        // The arms below walk an expression's children before comparing them
        // because the term of a scalar subquery comes from its walk.
        match expr {
            ast::Expr::BinaryOp { left, op, right } => {
                self.expr(left, scope);
                self.expr(right, scope);
                if matches!(
                    op,
                    ast::BinaryOperator::Eq
                        | ast::BinaryOperator::NotEq
                        | ast::BinaryOperator::Lt
                        | ast::BinaryOperator::LtEq
                        | ast::BinaryOperator::Gt
                        | ast::BinaryOperator::GtEq
                        | ast::BinaryOperator::Is
                        | ast::BinaryOperator::IsNot
                        // TODO: `MATCH` is SQLite's full-text search operator.
                        | ast::BinaryOperator::Match
                        | ast::BinaryOperator::NotMatch
                ) {
                    self.compare(left, right, scope);
                }
                if let operation @ Term::Arithmetic { .. } =
                    self.term(expr, scope)
                {
                    // A bind takes the type of the number on the other side.
                    let (left_term, right_term) =
                        (self.term(left, scope), self.term(right, scope));
                    self.bind(left, &right_term);
                    self.bind(right, &left_term);
                    self.operations.push(operation);
                }
            },
            ast::Expr::IsDistinctFrom(left, right)
            | ast::Expr::IsNotDistinctFrom(left, right) => {
                self.expr(left, scope);
                self.expr(right, scope);
                self.compare(left, right, scope);
            },
            ast::Expr::Like { expr, pattern, .. }
            | ast::Expr::ILike { expr, pattern, .. } => {
                self.expr(expr, scope);
                self.expr(pattern, scope);
                self.compare(expr, pattern, scope);
            },
            ast::Expr::Between { expr, low, high, .. } => {
                self.expr(expr, scope);
                self.expr(low, scope);
                self.expr(high, scope);
                self.compare(expr, low, scope);
                self.compare(expr, high, scope);
            },
            ast::Expr::In { expr, target, .. } => {
                self.expr(expr, scope);
                match target {
                    ast::InTarget::List(list) => {
                        for item in list {
                            self.expr(item, scope);
                            self.compare(expr, item, scope);
                        }
                    },
                    ast::InTarget::Subquery(query) => {
                        let outputs = self.query(query, Some(scope));
                        if let Some([output]) = outputs.as_deref() {
                            self.subqueries
                                .insert(query.span(), output.term.clone());
                            self.bind(expr, &output.term);
                            self.comparisons.push(Comparison {
                                left: self.term(expr, scope),
                                right: output.term.clone(),
                                location: expr.span().start,
                            });
                        }
                    },
                    _ => {},
                }
            },
            ast::Expr::Case { operand, conditions, else_result, .. } => {
                for expr in operand.iter().chain(else_result) {
                    self.expr(expr, scope);
                }
                for ast::CaseWhen { condition, result } in conditions {
                    self.expr(condition, scope);
                    self.expr(result, scope);
                    if let Some(operand) = operand {
                        self.compare(operand, condition, scope);
                    }
                }
            },
            ast::Expr::Function(function) => {
                if let ast::FunctionArguments::List(list) = &function.args {
                    for arg in &list.args {
                        if let ast::FunctionArg::Unnamed(
                            ast::FunctionArgExpr::Expr(expr),
                        ) = arg
                        {
                            self.expr(expr, scope);
                        }
                    }
                }
                if let Some(filter) = &function.filter {
                    self.expr(filter, scope);
                }
            },
            ast::Expr::Tuple(exprs) => {
                for expr in exprs {
                    self.expr(expr, scope);
                }
            },
            ast::Expr::Substring {
                expr: string,
                substring_from,
                substring_for,
                special,
                ..
            } => {
                // The standard `FROM` and `FOR` syntax is a compile error
                // because SQLite only rejects it when the query runs.
                //
                // TODO: This rule is SQLite's. It belongs to the dialect.
                if !special
                    && (substring_from.is_some() || substring_for.is_some())
                {
                    self.errors.push((
                        expr.span().start,
                        "SQLite writes this as `substr(x, start, length)`",
                    ));
                }
                for expr in [
                    Some(string),
                    substring_from.as_ref(),
                    substring_for.as_ref(),
                ]
                .into_iter()
                .flatten()
                {
                    self.expr(expr, scope);
                }
            },
            ast::Expr::Trim {
                expr: string,
                trim_where,
                trim_what,
                trim_characters,
                ..
            } => {
                // The standard `BOTH`, `LEADING` and `TRAILING` syntax is a
                // compile error for the same reason.
                //
                // TODO: This rule is SQLite's. It belongs to the dialect.
                if trim_where.is_some() || trim_what.is_some() {
                    self.errors.push((
                        expr.span().start,
                        "SQLite writes this as `trim(x, characters)`",
                    ));
                }
                for expr in core::iter::once(&**string)
                    .chain(trim_what.as_deref())
                    .chain(trim_characters.iter().flatten())
                {
                    self.expr(expr, scope);
                }
            },
            ast::Expr::Nested(expr)
            | ast::Expr::UnaryOp { expr, .. }
            | ast::Expr::Cast { expr, .. }
            | ast::Expr::Collate { expr, .. }
            | ast::Expr::IsNull { expr, .. }
            | ast::Expr::IsNotNull { expr, .. }
            | ast::Expr::IsTrue(expr)
            | ast::Expr::IsNotTrue(expr)
            | ast::Expr::IsFalse(expr)
            | ast::Expr::IsNotFalse(expr) => self.expr(expr, scope),
            ast::Expr::Exists { subquery, .. } => {
                self.query(subquery, Some(scope));
            },
            ast::Expr::Subquery(subquery) => {
                let outputs = self.query(subquery, Some(scope));
                if let Some([output]) = outputs.as_deref() {
                    self.subqueries
                        .insert(subquery.span(), output.term.clone());
                }
            },
            _ => {},
        }
    }

    #[expect(clippy::too_many_lines)]
    fn insert(&mut self, insert: &ast::Insert) -> Option<Vec<Output>> {
        let ast::TableObject::TableName(name) = &insert.table else {
            return None;
        };
        let table = last_ident(name)?;
        let table_location = name.span().start;

        let mut scope = Scope::new(None);
        scope.tables.push((table.clone(), Source::Schema(table.clone())));

        let columns = insert
            .columns
            .iter()
            .filter_map(|name| column(&table, name))
            .collect::<Vec<_>>();

        // A value goes into the column at its position in the column list, or
        // in the table if there's no list. Values past the list's end have no
        // column because counting them already reports the error.
        let target = |row: usize, index: usize, location: Location| {
            if columns.is_empty() {
                Some((Term::Position { row, index, location }, location))
            } else {
                let column = columns.get(index)?;
                Some((Term::Column(column.clone()), column.location))
            }
        };

        if let Some(source) = &insert.source {
            if let ast::SetExpr::Values(values) = &*source.body {
                for (row_index, row) in values.rows.iter().enumerate() {
                    let location = row
                        .content
                        .first()
                        .map_or(source.span().start, |value| {
                            value.span().start
                        });
                    self.count_values(
                        &table,
                        table_location,
                        &columns,
                        row.content.len(),
                        location,
                    );
                    for (index, value) in row.content.iter().enumerate() {
                        match target(row_index, index, value.span().start) {
                            Some((target, location)) => {
                                self.assign(target, location, value, &scope);
                            },
                            None => self.expr(value, &scope),
                        }
                    }
                }
            } else if let Some(outputs) = self.query(source, None) {
                let location = source.span().start;
                self.count_values(
                    &table,
                    table_location,
                    &columns,
                    outputs.len(),
                    location,
                );
                for (index, output) in outputs.into_iter().enumerate() {
                    let Some((target, location)) =
                        target(0, index, output.span.start)
                    else {
                        continue;
                    };
                    if let Term::Bind(bind) = output.term {
                        self.binds
                            .entry(bind)
                            .or_insert_with(|| target.clone());
                    }
                    self.comparisons.push(Comparison {
                        left: target,
                        right: output.term,
                        location,
                    });
                }
            }
        }

        self.writes.extend(columns.iter().map(|column| column.location));

        self.columns.extend(columns);

        self.assignments(&insert.assignments, &table, &scope);

        if let Some(ast::OnInsert::OnConflict(on_conflict)) = &insert.on {
            if let Some(ast::ConflictTarget::Columns { columns, predicate }) =
                &on_conflict.conflict_target
            {
                for column in columns {
                    self.columns.push(Column {
                        table: table.clone(),
                        column: column.value.clone(),
                        location: column.span.start,
                    });
                }
                if let Some(predicate) = predicate {
                    self.expr(predicate, &scope);
                }
            }

            if let ast::OnConflictAction::DoUpdate(update) = &on_conflict.action
            {
                let mut scope = Scope::new(None);
                scope
                    .tables
                    .push((table.clone(), Source::Schema(table.clone())));
                scope.excluded = Some(table.clone());
                self.assignments(&update.assignments, &table, &scope);
                if let Some(selection) = &update.selection {
                    self.expr(selection, &scope);
                }
            }
        }

        let returning = insert.returning.as_deref().unwrap_or(&[]);
        self.projection(returning, &scope);
        Some(self.outputs_of(returning, &scope))
    }

    /// Returns the output column of each item of a `SELECT` or `RETURNING`
    /// list.
    fn outputs_of(
        &self,
        items: &[ast::SelectItem],
        scope: &Scope<'_>,
    ) -> Vec<Output> {
        items
            .iter()
            .map(|item| {
                let (name, term) = match item {
                    // A column without an alias is named after the column it
                    // reads, if it reads one.
                    ast::SelectItem::UnnamedExpr(expr) => {
                        let name = match expr {
                            ast::Expr::Identifier(ident) => Some(&ident.value),
                            ast::Expr::CompoundIdentifier(parts) => {
                                parts.last().map(|ident| &ident.value)
                            },
                            _ => None,
                        };
                        (name.cloned(), self.term(expr, scope))
                    },
                    ast::SelectItem::ExprWithAlias { expr, alias } => {
                        (Some(alias.value.clone()), self.term(expr, scope))
                    },
                    ast::SelectItem::ExprWithAliases { expr, .. } => {
                        (None, self.term(expr, scope))
                    },
                    ast::SelectItem::Wildcard(_)
                    | ast::SelectItem::QualifiedWildcard(..) => {
                        (None, Term::Wildcard)
                    },
                };
                Output { name, term, span: item.span() }
            })
            .collect()
    }

    /// Walks the items of a `SELECT` or `RETURNING` list.
    fn projection(&mut self, items: &[ast::SelectItem], scope: &Scope<'_>) {
        for item in items {
            if let ast::SelectItem::UnnamedExpr(expr)
            | ast::SelectItem::ExprWithAlias { expr, .. }
            | ast::SelectItem::ExprWithAliases { expr, .. } = item
            {
                self.expr(expr, scope);
            }
        }
    }

    /// Walks a query and returns its output columns, if the macro knows them.
    fn query(
        &mut self,
        query: &ast::Query,
        outer: Option<&Scope<'_>>,
    ) -> Option<Vec<Output>> {
        self.query_with_scope(query, outer).1
    }

    fn query_with_scope<'s>(
        &mut self,
        query: &ast::Query,
        outer: Option<&'s Scope<'s>>,
    ) -> (Option<Scope<'s>>, Option<Vec<Output>>) {
        let num_ctes = self.ctes.len();

        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = cte.alias.name.value.clone();
                self.cte_names.push((name.clone(), cte.alias.name.span.start));
                if let Some(bind) = body_bind(&cte.query) {
                    let columns = self.bound_cte(bind, &cte.alias);
                    self.ctes.push((name, columns));
                    continue;
                }
                // A recursive CTE is in scope while its own body is walked.
                // It has no columns there because they're only known after
                // the walk.
                if with.recursive {
                    self.ctes.push((name.clone(), None));
                }
                let mut columns = self.query(&cte.query, outer);
                if with.recursive {
                    self.ctes.pop();
                }
                // The names after the CTE's name rename its columns.
                for (column, name) in
                    columns.iter_mut().flatten().zip(&cte.alias.columns)
                {
                    column.name = Some(name.name.value.clone());
                }
                self.ctes.push((name, columns));
            }
        }

        let (scope, outputs) = self.set_expr(&query.body, outer);

        // Only the `ORDER BY` of a plain `SELECT` is walked because the one
        // after a union can only name the union's columns.
        if let Some(scope) = &scope
            && let Some(order_by) = &query.order_by
            && let ast::OrderByKind::Expressions(exprs) = &order_by.kind
        {
            for ast::OrderByExpr { expr, .. } in exprs {
                self.expr(expr, scope);
            }
        }

        let integer = Term::Primitive(Primitive::Integer);
        match &query.limit_clause {
            Some(ast::LimitClause::LimitOffset { limit, offset, .. }) => {
                for expr in limit.iter().chain(offset.iter().map(|o| &o.value))
                {
                    self.bind(expr, &integer);
                }
            },
            Some(ast::LimitClause::OffsetCommaLimit { offset, limit }) => {
                self.bind(offset, &integer);
                self.bind(limit, &integer);
            },
            None => {},
        }

        self.ctes.truncate(num_ctes);

        (scope, outputs)
    }

    /// Walks a `SELECT` and returns the scope that its `ORDER BY` reads from
    /// and its output columns.
    fn select<'s>(
        &mut self,
        select: &ast::Select,
        outer: Option<&'s Scope<'s>>,
    ) -> (Scope<'s>, Vec<Output>) {
        let mut scope = Scope::new(outer);

        for table in &select.from {
            self.tables(table, &mut scope.tables, outer);
        }

        self.join_constraints(&select.from, &scope.tables, outer);

        self.projection(&select.projection, &scope);

        if let Some(selection) = &select.selection {
            self.expr(selection, &scope);
        }

        let outputs = self.outputs_of(&select.projection, &scope);

        // The aliases of the `SELECT` list come into scope only after the
        // `WHERE` because a column of a table takes precedence there.
        scope.aliases = select
            .projection
            .iter()
            .filter_map(|item| match item {
                ast::SelectItem::ExprWithAlias { alias, .. } => {
                    Some(alias.value.clone())
                },
                _ => None,
            })
            .collect();

        if let ast::GroupByExpr::Expressions(exprs, _) = &select.group_by {
            for expr in exprs {
                self.expr(expr, &scope);
            }
        }

        if let Some(having) = &select.having {
            self.expr(having, &scope);
        }

        (scope, outputs)
    }

    /// Walks the body of a query and returns the scope of its `ORDER BY` if
    /// the body is a plain `SELECT`, and its output columns if the macro knows
    /// them.
    fn set_expr<'s>(
        &mut self,
        set_expr: &ast::SetExpr,
        outer: Option<&'s Scope<'s>>,
    ) -> (Option<Scope<'s>>, Option<Vec<Output>>) {
        match set_expr {
            ast::SetExpr::Select(select) => {
                let (scope, outputs) = self.select(select, outer);
                (Some(scope), Some(outputs))
            },
            ast::SetExpr::Query(query) => (None, self.query(query, outer)),
            // The left side gives the outputs because both sides of a union
            // have the same columns.
            ast::SetExpr::SetOperation { left, right, .. } => {
                let (_, outputs) = self.set_expr(left, outer);
                self.set_expr(right, outer);
                (None, outputs)
            },
            // We walk a write here because the parser puts a write that follows
            // a `WITH` in the body of a query. Only here are the query's CTEs
            // in scope.
            ast::SetExpr::Insert(statement)
            | ast::SetExpr::Update(statement)
            | ast::SetExpr::Delete(statement) => {
                (None, self.statement(statement))
            },
            _ => (None, None),
        }
    }

    /// Walks a statement and returns its output columns, if the macro knows
    /// them.
    fn statement(&mut self, statement: &ast::Statement) -> Option<Vec<Output>> {
        match statement {
            ast::Statement::Query(query) => self.query(query, None),
            ast::Statement::Insert(insert) => self.insert(insert),
            ast::Statement::Update(update) => Some(self.update(update)),
            ast::Statement::Delete(delete) => Some(self.delete(delete)),
            _ => None,
        }
    }

    #[expect(clippy::too_many_lines)]
    fn table_factor(
        &mut self,
        factor: &ast::TableFactor,
        tables: &mut Vec<(String, Source)>,
        outer: Option<&Scope<'_>>,
    ) {
        match factor {
            ast::TableFactor::Table { name, alias, args, .. } => {
                let Some(name) = last_ident(name) else { return };
                let alias =
                    alias.as_ref().map_or(&name, |alias| &alias.name.value);
                // A table with arguments is a table-valued function like
                // `json_each`, and its arguments can read the tables before it.
                if let Some(args) = args {
                    let mut scope = Scope::new(outer);
                    scope.tables.clone_from(tables);
                    for arg in &args.args {
                        if let ast::FunctionArg::Unnamed(
                            ast::FunctionArgExpr::Expr(expr),
                        ) = arg
                        {
                            self.expr(expr, &scope);
                        }
                    }
                    // Only some columns have a type because `key`, `value`
                    // and `atom` hold whatever the JSON holds.
                    //
                    // TODO: These are the columns of SQLite's JSON functions.
                    let source = if name == "json_each" || name == "json_tree" {
                        let column = |name: &str, term| Output {
                            name: Some(name.to_owned()),
                            term,
                            span: factor.span(),
                        };
                        let text = || Term::Primitive(Primitive::Text);
                        let integer = || Term::Primitive(Primitive::Integer);
                        Source::Derived(vec![
                            column("key", Term::Unknown),
                            column("value", Term::Unknown),
                            column("type", text()),
                            column("atom", Term::Unknown),
                            column("id", integer()),
                            column(
                                "parent",
                                Term::Optional(Box::new(integer())),
                            ),
                            column("fullkey", text()),
                            column("path", text()),
                            column("json", text()),
                            column("root", text()),
                        ])
                    } else {
                        Source::Untyped
                    };
                    tables.push((alias.clone(), source));
                    return;
                }
                // The innermost CTE with the name shadows the others and the
                // schema's tables.
                let source = match self
                    .ctes
                    .iter()
                    .rev()
                    .find(|(cte, _)| *cte == name)
                {
                    Some((_, Some(columns))) => {
                        Source::Derived(columns.clone())
                    },
                    Some((_, None)) => Source::Untyped,
                    None => Source::Schema(name.clone()),
                };
                tables.push((alias.clone(), source));
            },
            ast::TableFactor::Derived { subquery, alias, .. } => {
                let columns = self.query(subquery, outer);
                if let Some(alias) = alias {
                    let source =
                        columns.map_or(Source::Untyped, Source::Derived);
                    tables.push((alias.name.value.clone(), source));
                }
            },
            // A join in parentheses is its own join group. Its `RIGHT JOIN`s
            // only make the tables in the parentheses nullable, and its `ON`
            // constraints only read those tables.
            ast::TableFactor::NestedJoin { table_with_joins, .. } => {
                let mut group = Vec::new();
                self.tables(table_with_joins, &mut group, outer);
                self.join_constraints(
                    core::slice::from_ref(&**table_with_joins),
                    &group,
                    outer,
                );
                tables.extend(group);
            },
            _ => {},
        }
    }

    /// Walks the `ON` constraints of the joins in `from`. The constraints can
    /// read every table in `tables`.
    fn join_constraints(
        &mut self,
        from: &[ast::TableWithJoins],
        tables: &[(String, Source)],
        outer: Option<&Scope<'_>>,
    ) {
        let mut scope = Scope::new(outer);
        scope.tables = tables.to_vec();
        for join in from.iter().flat_map(|table| &table.joins) {
            if let Some(ast::JoinConstraint::On(on)) =
                constraint(&join.join_operator)
            {
                self.expr(on, &scope);
            }
        }
    }

    fn tables(
        &mut self,
        table: &ast::TableWithJoins,
        tables: &mut Vec<(String, Source)>,
        outer: Option<&Scope<'_>>,
    ) {
        self.table_factor(&table.relation, tables, outer);
        for join in &table.joins {
            let joined = tables.len();
            self.table_factor(&join.relation, tables, outer);
            // A table on the side of an outer join without a matching row has
            // NULL columns. The left side of a `RIGHT JOIN` is every table that
            // comes before it in the `FROM` clause.
            let nullable = match join.join_operator {
                ast::JoinOperator::Left(_)
                | ast::JoinOperator::LeftOuter(_) => joined..tables.len(),
                ast::JoinOperator::Right(_)
                | ast::JoinOperator::RightOuter(_) => 0..joined,
                ast::JoinOperator::FullOuter(_) => 0..tables.len(),
                _ => continue,
            };
            for (_, source) in &mut tables[nullable] {
                let inner = core::mem::replace(source, Source::Untyped);
                *source = Source::Nullable(Box::new(inner));
            }
        }
    }

    /// Returns the term of an expression.
    #[expect(clippy::too_many_lines)]
    fn term(&self, expr: &ast::Expr, scope: &Scope<'_>) -> Term {
        if let Some(index) = placeholder(expr) {
            return Term::Bind(index);
        }

        if let Some(reference) = resolve(expr, scope) {
            return reference_term(reference);
        }

        let term = |expr: &ast::Expr| self.term(expr, scope);

        let condition = |left: &ast::Expr, right: &ast::Expr| {
            Term::Condition(Box::new(term(left)), Box::new(term(right)))
        };

        let subquery = |query: &ast::Query| {
            self.subqueries.get(&query.span()).cloned().unwrap_or(Term::Unknown)
        };

        match expr {
            ast::Expr::Nested(expr) => term(expr),
            // These are never NULL, even when what they test is.
            ast::Expr::Exists { .. }
            | ast::Expr::IsNull { .. }
            | ast::Expr::IsNotNull { .. }
            | ast::Expr::IsDistinctFrom(..)
            | ast::Expr::IsNotDistinctFrom(..)
            | ast::Expr::BinaryOp {
                op: ast::BinaryOperator::Is | ast::BinaryOperator::IsNot,
                ..
            } => Term::Primitive(Primitive::Boolean),
            ast::Expr::BinaryOp {
                left,
                op:
                    ast::BinaryOperator::Eq
                    | ast::BinaryOperator::NotEq
                    | ast::BinaryOperator::Lt
                    | ast::BinaryOperator::LtEq
                    | ast::BinaryOperator::Gt
                    | ast::BinaryOperator::GtEq
                    | ast::BinaryOperator::Match
                    | ast::BinaryOperator::NotMatch
                    | ast::BinaryOperator::And
                    | ast::BinaryOperator::Or,
                right,
            } => condition(left, right),
            ast::Expr::Like { expr, pattern, .. } => condition(expr, pattern),
            ast::Expr::Between { expr, low, high, .. } => Term::Condition(
                Box::new(term(expr)),
                Box::new(condition(low, high)),
            ),
            ast::Expr::In { expr, target, .. } => match target {
                ast::InTarget::List(list) => {
                    list.iter().fold(term(expr), |all, item| {
                        Term::Condition(Box::new(all), Box::new(term(item)))
                    })
                },
                ast::InTarget::Subquery(query) => Term::Condition(
                    Box::new(term(expr)),
                    Box::new(subquery(query)),
                ),
                _ => Term::Unknown,
            },
            // A scalar subquery is NULL when it returns no row.
            ast::Expr::Subquery(query) => {
                Term::Optional(Box::new(subquery(query)))
            },
            ast::Expr::Case { conditions, else_result, .. } => Term::Case {
                branches: conditions
                    .iter()
                    .map(|branch| term(&branch.result))
                    .collect(),
                otherwise: else_result
                    .as_ref()
                    .map(|expr| Box::new(term(expr))),
                location: expr.span().start,
            },
            // `->` returns the JSON text at a path, or NULL if there's nothing
            // there. `->>` returns an SQL value of whatever type the JSON
            // holds.
            //
            // TODO: These are SQLite's JSON operators.
            ast::Expr::BinaryOp { op: ast::BinaryOperator::Arrow, .. } => {
                Term::Optional(Box::new(Term::Primitive(Primitive::Text)))
            },
            ast::Expr::BinaryOp {
                left,
                op:
                    op @ (ast::BinaryOperator::Plus
                    | ast::BinaryOperator::Minus
                    | ast::BinaryOperator::Multiply
                    | ast::BinaryOperator::Divide
                    | ast::BinaryOperator::Modulo),
                right,
            } => Term::Arithmetic {
                left: Box::new(term(left)),
                right: Box::new(term(right)),
                divides: matches!(
                    op,
                    ast::BinaryOperator::Divide | ast::BinaryOperator::Modulo
                ),
                span: expr.span(),
            },
            ast::Expr::BinaryOp {
                left,
                op: ast::BinaryOperator::StringConcat,
                right,
            } => {
                Term::Concatenation(Box::new(term(left)), Box::new(term(right)))
            },
            // `-x` has the type of `0 - x`.
            ast::Expr::UnaryOp {
                op: ast::UnaryOperator::Minus,
                expr: operand,
            } => Term::Arithmetic {
                left: Box::new(Term::Primitive(Primitive::Integer)),
                right: Box::new(term(operand)),
                divides: false,
                span: expr.span(),
            },
            ast::Expr::UnaryOp { op: ast::UnaryOperator::Plus, expr } => {
                term(expr)
            },
            // `NOT x` is NULL exactly when `x` is, like a condition on `x` and
            // itself.
            ast::Expr::UnaryOp { op: ast::UnaryOperator::Not, expr } => {
                condition(expr, expr)
            },
            ast::Expr::Cast { expr, data_type, .. } => {
                match cast_type(data_type) {
                    Some(to) => Term::Cast { term: Box::new(term(expr)), to },
                    None => Term::Unknown,
                }
            },
            // The parser has its own nodes for `substr` and `trim`, but SQLite
            // calls them like any other function.
            //
            // TODO: Both spellings of `substr` map to SQLite's name. The
            // dialect should name the function.
            ast::Expr::Substring {
                expr: string,
                substring_from,
                substring_for,
                ..
            } => Term::Function {
                name: "substr".to_owned(),
                args: [
                    Some(string),
                    substring_from.as_ref(),
                    substring_for.as_ref(),
                ]
                .into_iter()
                .flatten()
                .map(|arg| term(arg))
                .collect(),
                location: expr.span().start,
            },
            ast::Expr::Trim {
                expr: string,
                trim_where: None,
                trim_what: None,
                trim_characters,
                ..
            } => Term::Function {
                name: "trim".to_owned(),
                args: core::iter::once(&**string)
                    .chain(trim_characters.iter().flatten())
                    .map(&term)
                    .collect(),
                location: expr.span().start,
            },
            ast::Expr::Function(function) => {
                let (Some(name), ast::FunctionArguments::List(list)) =
                    (last_ident(&function.name), &function.args)
                else {
                    return Term::Unknown;
                };
                // These functions have no declared type because, like `->>`,
                // they return a SQL value of whatever type the JSON holds.
                //
                // TODO: These are SQLite's JSON functions.
                if matches!(
                    name.to_lowercase().as_str(),
                    "json_extract" | "jsonb_extract"
                ) {
                    return Term::Unknown;
                }
                let args = list
                    .args
                    .iter()
                    .filter_map(|arg| match arg {
                        ast::FunctionArg::Unnamed(
                            ast::FunctionArgExpr::Expr(expr),
                        ) => Some(term(expr)),
                        // A `*` argument is dropped because dialects declare
                        // `count(*)` as a `count` with no arguments.
                        ast::FunctionArg::Unnamed(
                            ast::FunctionArgExpr::Wildcard,
                        ) => None,
                        _ => Some(Term::Unknown),
                    })
                    .collect();
                Term::Function {
                    name,
                    args,
                    location: function.name.span().start,
                }
            },
            ast::Expr::Value(value) => match &value.value {
                ast::Value::Number(number, _)
                    if number.contains(['.', 'e', 'E']) =>
                {
                    Term::Primitive(Primitive::Real)
                },
                ast::Value::Number(..) => Term::Primitive(Primitive::Integer),
                ast::Value::SingleQuotedString(_) => {
                    Term::Primitive(Primitive::Text)
                },
                ast::Value::Boolean(_) => Term::Primitive(Primitive::Boolean),
                _ => Term::Unknown,
            },
            _ => Term::Unknown,
        }
    }

    fn update(&mut self, update: &ast::Update) -> Vec<Output> {
        let mut scope = Scope::new(None);

        self.tables(&update.table, &mut scope.tables, None);

        // The `FROM` tables are walked on their own because they form a join
        // group without the updated table. A `RIGHT JOIN` among them doesn't
        // make the updated table nullable, and their `ON` constraints can't
        // read it.
        if let Some(
            ast::UpdateTableFromKind::BeforeSet(tables)
            | ast::UpdateTableFromKind::AfterSet(tables),
        ) = &update.from
        {
            let mut from = Vec::new();
            for table in tables {
                self.tables(table, &mut from, None);
            }
            self.join_constraints(tables, &from, None);
            scope.tables.extend(from);
        }

        if let ast::TableFactor::Table { name, .. } = &update.table.relation
            && let Some(table) = last_ident(name)
        {
            self.assignments(&update.assignments, &table, &scope);
        }

        if let Some(selection) = &update.selection {
            self.expr(selection, &scope);
        }

        let returning = update.returning.as_deref().unwrap_or(&[]);
        self.projection(returning, &scope);
        self.outputs_of(returning, &scope)
    }
}

impl<'a> Scope<'a> {
    fn new(outer: Option<&'a Self>) -> Self {
        Self { tables: Vec::new(), aliases: Vec::new(), excluded: None, outer }
    }
}

fn constraint(operator: &ast::JoinOperator) -> Option<&ast::JoinConstraint> {
    match operator {
        ast::JoinOperator::Join(constraint)
        | ast::JoinOperator::Inner(constraint)
        | ast::JoinOperator::Left(constraint)
        | ast::JoinOperator::LeftOuter(constraint)
        | ast::JoinOperator::Right(constraint)
        | ast::JoinOperator::RightOuter(constraint)
        | ast::JoinOperator::FullOuter(constraint)
        | ast::JoinOperator::CrossJoin(constraint)
        | ast::JoinOperator::Semi(constraint)
        | ast::JoinOperator::LeftSemi(constraint)
        | ast::JoinOperator::RightSemi(constraint)
        | ast::JoinOperator::Anti(constraint)
        | ast::JoinOperator::LeftAnti(constraint)
        | ast::JoinOperator::RightAnti(constraint)
        | ast::JoinOperator::StraightJoin(constraint)
        | ast::JoinOperator::AsOf { constraint, .. } => Some(constraint),
        _ => None,
    }
}

/// Returns the type of the values that a `CAST` to `data_type` produces, or
/// `None` for a `NUMERIC` cast.
///
/// SQLite picks the type from the words in the type's name
/// (<https://www.sqlite.org/datatype3.html#determination_of_column_affinity>).
//
// TODO: These are SQLite's rules. Other dialects name their types differently.
fn cast_type(data_type: &ast::DataType) -> Option<Primitive> {
    let name = data_type.to_string().to_uppercase();
    if name.contains("INT") {
        Some(Primitive::Integer)
    } else if ["CHAR", "CLOB", "TEXT"].iter().any(|word| name.contains(word)) {
        Some(Primitive::Text)
    } else if name.contains("BLOB") {
        Some(Primitive::Blob)
    } else if ["REAL", "FLOA", "DOUB"].iter().any(|word| name.contains(word)) {
        Some(Primitive::Real)
    } else {
        None
    }
}

/// Returns the column of `table` whose name is the last part of `name`.
fn column(table: &str, name: &ast::ObjectName) -> Option<Column> {
    match name.0.last()? {
        ast::ObjectNamePart::Identifier(ident) => Some(Column {
            table: table.to_owned(),
            column: ident.value.clone(),
            location: ident.span.start,
        }),
        ast::ObjectNamePart::Function(_) => None,
    }
}

fn last_ident(name: &ast::ObjectName) -> Option<String> {
    match name.0.last()? {
        ast::ObjectNamePart::Identifier(ident) => Some(ident.value.clone()),
        ast::ObjectNamePart::Function(_) => None,
    }
}

/// Returns the zero-based index of the bind in `expr`.
fn placeholder(expr: &ast::Expr) -> Option<usize> {
    let ast::Expr::Value(ast::ValueWithSpan {
        value: ast::Value::Placeholder(placeholder),
        ..
    }) = expr
    else {
        return None;
    };
    placeholder.strip_prefix('?')?.parse::<usize>().ok()?.checked_sub(1)
}

/// Returns the query parsed in place of the CTE body bound at `bind`.
pub(crate) fn body_query(bind: usize) -> String {
    // This name can't collide with a user's table because `sql!` quotes names
    // with square brackets.
    format!("SELECT * FROM \"bind {bind}\"")
}

/// Returns the index of the bind that a CTE's body stands for, or `None` if the
/// body is a query of its own.
fn body_bind(query: &ast::Query) -> Option<usize> {
    let ast::SetExpr::Select(select) = &*query.body else { return None };
    let [table] = select.from.as_slice() else { return None };
    let ast::TableFactor::Table { name, .. } = &table.relation else {
        return None;
    };
    let [ast::ObjectNamePart::Identifier(ident)] = name.0.as_slice() else {
        return None;
    };
    if ident.quote_style != Some('"') {
        return None;
    }
    ident.value.strip_prefix("bind ")?.parse().ok()
}

/// Returns whether a statement only reads the database.
fn reads_only(statement: &ast::Statement) -> bool {
    /// A [`Visitor`](ast::Visitor) that stops at the first part of a query
    /// that can write.
    struct FindWrite;

    impl ast::Visitor for FindWrite {
        type Break = ();

        fn pre_visit_select(
            &mut self,
            select: &ast::Select,
        ) -> ControlFlow<()> {
            // A `SELECT INTO` creates a table in some dialects.
            if select.into.is_some() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        }

        fn pre_visit_statement(
            &mut self,
            _: &ast::Statement,
        ) -> ControlFlow<()> {
            ControlFlow::Break(())
        }
    }

    let ast::Statement::Query(query) = statement else { return false };

    // We visit every node of the query instead of the places where a write is
    // known to hide. The parser accepts writes in places like `FROM (INSERT …
    // RETURNING …)` and `IN (DELETE … RETURNING …)`, and a place we missed
    // would let a write pass as a read.
    query.visit(&mut FindWrite).is_continue()
}

/// Returns the term of the column that a reference refers to.
fn reference_term(reference: Reference) -> Term {
    match reference {
        Reference::Column(column) => Term::Column(column),
        Reference::Derived(term) => term,
        Reference::Nullable(reference) => {
            Term::Optional(Box::new(reference_term(*reference)))
        },
        Reference::Untyped | Reference::Error(..) => Term::Unknown,
    }
}

/// Returns what `expr` refers to among the tables of `scope` and its outer
/// scopes, or `None` if `expr` isn't a reference to a column.
#[expect(clippy::too_many_lines)]
fn resolve(expr: &ast::Expr, scope: &Scope<'_>) -> Option<Reference> {
    fn column(table: &str, column: &ast::Ident) -> Reference {
        Reference::Column(Column {
            table: table.to_owned(),
            column: column.value.clone(),
            location: column.span.start,
        })
    }

    fn column_of(source: &Source, ident: &ast::Ident) -> Reference {
        match source {
            Source::Schema(table) => column(table, ident),
            Source::Derived(columns) => {
                let named = |output: &&Output| {
                    output.name.as_deref() == Some(ident.value.as_str())
                };
                match columns.iter().find(named) {
                    Some(output) => Reference::Derived(output.term.clone()),
                    // A column without a name could be the one it refers to.
                    None if columns
                        .iter()
                        .any(|output| output.name.is_none()) =>
                    {
                        Reference::Untyped
                    },
                    None => Reference::Error(
                        ident.span.start,
                        "this table has no column with this name",
                    ),
                }
            },
            Source::Untyped => Reference::Untyped,
            Source::Nullable(source) => match column_of(source, ident) {
                reference @ (Reference::Untyped | Reference::Error(..)) => {
                    reference
                },
                reference => Reference::Nullable(Box::new(reference)),
            },
        }
    }

    let mut current = Some(scope);

    match expr {
        // An unqualified column belongs to the innermost scope with tables.
        // Columns of outer tables have to be qualified because the macro can't
        // tell which table has a column.
        ast::Expr::Identifier(ident) => {
            while let Some(scope) = current {
                if scope.aliases.contains(&ident.value) {
                    return Some(Reference::Untyped);
                }
                match scope.tables.as_slice() {
                    [] => current = scope.outer,
                    [(_, source)] => return Some(column_of(source, ident)),
                    _ => {
                        return Some(Reference::Error(
                            ident.span.start,
                            "qualify this column with its table because the \
                             query reads from several tables",
                        ));
                    },
                }
            }
            Some(Reference::Error(
                ident.span.start,
                "this query has no table with this column",
            ))
        },
        ast::Expr::CompoundIdentifier(parts) => {
            let [table, ident] = parts.as_slice() else {
                return Some(Reference::Untyped);
            };
            while let Some(scope) = current {
                if table.value == "excluded"
                    && let Some(excluded) = &scope.excluded
                {
                    return Some(column(excluded, ident));
                }
                if let Some((_, source)) =
                    scope.tables.iter().find(|(name, _)| *name == table.value)
                {
                    return Some(column_of(source, ident));
                }
                current = scope.outer;
            }
            Some(Reference::Error(
                table.span.start,
                "this query has no table with this name",
            ))
        },
        _ => None,
    }
}
