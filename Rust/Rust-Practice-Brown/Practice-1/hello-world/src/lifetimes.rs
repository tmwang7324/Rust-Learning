/* Lifetimes
    - Lifetimes are another kind of generic that ensures references are valid as long as we need them to be.
    - They prevent dangling references, where freed memory is still referenced.
    - Lifetime annotations are declared with `'[any letter]` syntax.
    - Lifetime annotations CANNOT extend the lifetime of a reference.
*/
// fn longest(x: &str, y: &str) -> &str { // => Compiler error since x and y have ambiguous lifetimes by rule 1 of lifetime elision
//     if x.len() > y.len() { x } else { y }
// }

fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() > y.len() { x } else { y }
}


pub struct ImportantExcerpt<'a> {
    pub part: &'a str,
}

impl<'a> ImportantExcerpt<'a> {
    fn new(novel: &'a String) -> Self {
        let first_sentence = novel.split('.').next().unwrap();
        ImportantExcerpt { part: first_sentence }
    }
}