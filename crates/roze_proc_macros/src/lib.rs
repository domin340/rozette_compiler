use proc_macro::{
    TokenStream,
    TokenTree::{Group, Ident},
};

#[proc_macro]
pub fn symbols(input: TokenStream) -> TokenStream {
    let mut input = input.into_iter();
    let (Some(Ident(name)), Some(Group(kw))) = (input.next(), input.next()) else {
        panic!("expected `keywords {{ ... }}` first")
    };
    assert_eq!(
        name.to_string(),
        "keywords",
        "first group must be `keywords`"
    );

    let kw: Vec<String> = kw.stream().into_iter().map(|t| t.to_string()).collect();
    let rest: Vec<String> = input
        .filter_map(|t| {
            if let Group(g) = t {
                Some(g.stream())
            } else {
                None
            }
        })
        .flatten()
        .map(|t| t.to_string())
        .collect();

    let items: String = kw.iter().chain(&rest).map(|s| format!("{s:?},")).collect();

    let kw_constants = kw
        .iter()
        .enumerate()
        .map(|(idx, name)| format!("pub const {}: u32 = {idx};", name.to_uppercase()))
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        "pub static SYMBOLS: [&str; {}] = [{items}];
        pub mod kw {{ {kw_constants} pub const COUNT: usize = {}; }}",
        kw.len() + rest.len(),
        kw.len()
    )
    .parse()
    .unwrap()
}
