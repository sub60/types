use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Path, Token, Type};

use crate::sql::name_type;

pub(crate) fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let Tables { schema, tables } = syn::parse2(input)?;

    let impls = tables.into_iter().map(|table| {
        let name = &table
            .segments
            .last()
            .expect("a path has at least one segment")
            .ident;
        let name = name_type(name);
        quote! {
            impl ::sub60_sql::typing::HasTable<#name> for #schema {
                type Table = #table;
            }
        }
    });

    Ok(quote!(#(#impls)*))
}

struct Tables {
    schema: Type,
    tables: Punctuated<Path, Token![,]>,
}

impl Parse for Tables {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let schema = input.parse()?;
        input.parse::<Token![:]>()?;
        let tables = Punctuated::parse_terminated(input)?;
        Ok(Self { schema, tables })
    }
}
