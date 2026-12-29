use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{FnArg, ItemFn, LitStr, Pat, Type, parse_macro_input};

fn method_attr(method: &str, attr: TokenStream, item: TokenStream) -> TokenStream {
    let name = parse_macro_input!(attr as LitStr);
    let function = parse_macro_input!(item as ItemFn);
    let fn_name = function.sig.ident.clone();
    let plain_name = fn_name.to_string();
    let plain_name = plain_name.trim_start_matches("r#");
    let call_name = format_ident!("__call_{}", plain_name);
    let vis = function.vis.clone();
    let attrs = function.attrs.clone();
    let inputs = function.sig.inputs.clone();
    let output = function.sig.output.clone();
    let block = function.block.clone();
    let kind = syn::Ident::new(method, proc_macro2::Span::call_site());

    let mut path_ty: Option<Type> = None;
    let mut query_ty: Option<Type> = None;
    let mut body_ty: Option<Type> = None;
    let mut call_slots = Vec::new();

    for arg in &inputs {
        let FnArg::Typed(pat_type) = arg else {
            return syn::Error::new_spanned(arg, "self is not supported")
                .to_compile_error()
                .into();
        };
        let ty = (*pat_type.ty).clone();
        let arg_name = match &*pat_type.pat {
            Pat::Ident(ident) => ident.ident.clone(),
            _ => {
                return syn::Error::new_spanned(
                    pat_type,
                    "handler arguments must be named path, query or body",
                )
                .to_compile_error()
                .into();
            }
        };

        let name_str = arg_name.to_string();
        let trimmed = name_str.trim_start_matches('_');
        let role = match trimmed {
            "path" => Some(0),
            "query" => Some(1),
            "body" => Some(2),
            _ => {
                if is_type_named(&ty, "Path") {
                    Some(0)
                } else if is_type_named(&ty, "Body")
                    || is_type_named(&ty, "NoBody")
                    || is_type_named(&ty, "JsonBody")
                    || is_type_named(&ty, "StreamBody")
                    || is_type_named(&ty, "OptionsBody")
                {
                    Some(2)
                } else if is_type_named(&ty, "Query") || is_type_named(&ty, "NoQuery") {
                    Some(1)
                } else {
                    None
                }
            }
        };

        let slot = match role {
            Some(slot) if slot == 0 && path_ty.is_none()
                || slot == 1 && query_ty.is_none()
                || slot == 2 && body_ty.is_none() =>
            {
                slot
            }
            _ => {
                if path_ty.is_none() {
                    0
                } else if query_ty.is_none() {
                    1
                } else if body_ty.is_none() {
                    2
                } else {
                    return syn::Error::new_spanned(
                        pat_type,
                        "expected at most path, query and body arguments",
                    )
                    .to_compile_error()
                    .into();
                }
            }
        };

        match slot {
            0 => path_ty = Some(ty),
            1 => query_ty = Some(ty),
            _ => body_ty = Some(ty),
        }
        call_slots.push(slot);
    }

    let call_args: Vec<_> = call_slots
        .iter()
        .map(|slot| match slot {
            0 => quote!(path),
            1 => quote!(query),
            _ => quote!(body),
        })
        .collect();

    let path_ty = path_ty.unwrap_or_else(|| syn::parse_quote!(()));
    let query_ty = query_ty.unwrap_or_else(|| syn::parse_quote!(crate::common::cli::registry::NoQuery));
    let body_ty = body_ty.unwrap_or_else(|| syn::parse_quote!(crate::common::cli::registry::NoBody));

    quote! {
        #(#attrs)*
        #[allow(non_camel_case_types)]
        #vis struct #fn_name;

        #[allow(non_snake_case)]
        async fn #call_name(#inputs) #output {
            #block
        }

        impl crate::common::cli::registry::EndpointDef for #fn_name {
            type Path = #path_ty;
            type Query = #query_ty;
            type Body = #body_ty;

            const NAME: &'static str = #name;
            const KIND: crate::cli::Kind = crate::cli::Kind::#kind;

            async fn execute(
                path: Self::Path,
                query: Self::Query,
                body: Self::Body,
            ) #output {
                #call_name(#(#call_args),*).await
            }
        }
    }
    .into()
}

fn is_type_named(ty: &Type, name: &str) -> bool {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .map(|segment| segment.ident == name)
            .unwrap_or(false),
        Type::Reference(reference) => is_type_named(&reference.elem, name),
        _ => false,
    }
}

#[proc_macro_attribute]
pub fn get(attr: TokenStream, item: TokenStream) -> TokenStream {
    method_attr("Get", attr, item)
}

#[proc_macro_attribute]
pub fn post(attr: TokenStream, item: TokenStream) -> TokenStream {
    method_attr("Post", attr, item)
}
