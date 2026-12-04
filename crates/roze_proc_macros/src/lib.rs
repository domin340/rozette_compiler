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

    let kw_array_elements = (0..kw.len())
        .map(|idx| format!("Symbol({idx})"))
        .collect::<Vec<String>>()
        .join(",");

    format!(
        "pub static SYMBOLS: [&str; {}] = [{items}];
        pub static KEYWORD_ARRAY: [Symbol; {}] = [{kw_array_elements}];",
        kw.len() + rest.len(),
        kw.len()
    )
    .parse()
    .unwrap()
}
