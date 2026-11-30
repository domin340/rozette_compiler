use proc_macro::{TokenStream, TokenTree::Group};

#[proc_macro]
pub fn symbols(input: TokenStream) -> TokenStream {
    let items: Vec<String> = input
        .into_iter()
        .filter_map(|t| {
            if let Group(g) = t {
                Some(g.stream())
            } else {
                None
            }
        })
        .flatten()
        .map(|t| format!("{:?},", t.to_string()))
        .collect();

    format!(
        "pub static SYMBOLS: [&str; {}] = [{}];",
        items.len(),
        items.concat()
    )
    .parse()
    .unwrap()
}
