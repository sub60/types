use proc_macro2::TokenStream;
use quote::quote;
use syn::ext::IdentExt as _;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, Ident, Token, Type, Visibility, braced};

use crate::sql::name_type;

pub(crate) fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let Table { visibility, name, columns } = syn::parse2(input)?;

    let mut impls = Vec::new();

    let mut count = 0_usize;

    for Column { name: field, ty, is_named_only, is_read_only } in columns {
        impls.push(column(
            &visibility,
            &name,
            &field,
            &quote!(#ty),
            is_read_only,
        ));
        if !is_named_only {
            impls.push(quote! {
                impl ::sub60_sql::typing::ColumnAt<#count> for #name {
                    type Type = #ty;
                }
            });
            count += 1;
        }
    }

    Ok(quote! {
        #[allow(non_camel_case_types)]
        #visibility enum #name {}

        impl ::sub60_sql::typing::Table for #name {}

        impl ::sub60_sql::typing::HasColumns<#count> for #name {
            type Table = Self;
        }

        #(#impls)*
    })
}

#[expect(clippy::too_many_arguments)]
pub(crate) fn column(
    visibility: &Visibility,
    table: &Ident,
    field: &Ident,
    ty: &TokenStream,
    is_read_only: bool,
) -> TokenStream {
    let access = if is_read_only {
        quote!(::sub60_sql::typing::ReadOnly)
    } else {
        quote!(::sub60_sql::typing::ReadWrite)
    };
    let label = field.unraw().to_string();
    let name = name_type(field);

    quote! {
        impl #table {
            #[allow(non_upper_case_globals)]
            #visibility const #field: ::sub60_sql::Column<Self, #name>
                = ::sub60_sql::Column(::core::marker::PhantomData);
        }

        impl ::sub60_sql::typing::HasColumn<#name> for #table {
            const NAME: &'static str = #label;

            type Type = #ty;
            type Access = #access;
        }
    }
}

struct Table {
    visibility: Visibility,
    name: Ident,
    columns: Punctuated<Column, Token![,]>,
}

struct Column {
    name: Ident,
    ty: Type,
    /// Whether statements can only use the column by naming it, like `rowid`.
    /// Positional `INSERT`s skip such a column.
    is_named_only: bool,
    /// Whether statements can't write the column, like a generated column.
    is_read_only: bool,
}

impl Parse for Table {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let visibility = input.parse()?;
        let name = input.parse()?;
        let content;
        braced!(content in input);
        let columns = content.parse_terminated(Column::parse, Token![,])?;
        Ok(Self { visibility, name, columns })
    }
}

impl Parse for Column {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut is_named_only = false;
        let mut is_read_only = false;
        for attribute in input.call(Attribute::parse_outer)? {
            if attribute.path().is_ident("named_only") {
                is_named_only = true;
            } else if attribute.path().is_ident("read_only") {
                is_read_only = true;
            } else {
                return Err(syn::Error::new_spanned(
                    attribute,
                    "a column can only be `#[named_only]` or `#[read_only]`",
                ));
            }
        }
        let name = input.parse()?;
        input.parse::<Token![:]>()?;
        let ty = input.parse()?;
        Ok(Self { name, ty, is_named_only, is_read_only })
    }
}
