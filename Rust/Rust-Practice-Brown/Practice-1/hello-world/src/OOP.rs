use std::fmt::Display;
/* Generics
    - Used to create definitions for type-ambiguous items like function signatures or structs
    - must restrict types with `where` or trait bounds to perform comparisons, calculations, etc.

    - FUNCTIONS
        - Can take type parameters like `fn foo<T>(x: T) {}`
    - STRUCTS
        - Can have type parameters like `struct Point<T> { x: T, y: T }`
        - Can implement methods for generics with `impl<T> Point<T> { ... }`

 */
// trait bound example
pub fn largest_ele<T: Display + PartialOrd> (list: &[T]) -> &T {
    let mut largest: &T = &list[0];
    for item in list {
        // largest = item; // this works because we are just assigning references
        if item > largest { // doesn't compile because item and largest cannot be compared
            largest = item; 
        }
    }
    println!("{}", largest);
    largest
}

// generic functions example with bound
pub fn g_largest_ele(list: &[impl PartialOrd + Display]) -> &(impl PartialOrd + Display) {
    let mut largest = &list[0];
    for item in list {
        if item > largest {
            largest = item;
        }
    }
    println!("{}", largest);
    largest
}

//where example
pub fn w_largest_ele<T>(list: &[T]) -> &T 
where T: Display + PartialOrd {
    let mut largest = &list[0];
    for item in list {
        if item > largest {
            largest = item;
        }
    }
    largest
}

pub struct Point<T> {
    x: T,
    y: T,
}

impl<T> Point<T> {
        fn new(x: T, y: T) -> Self {
            Self { x, y }
        }

        fn x(&self) -> &T {
            // if &self.x > &self.y { // causes compile error because T cannot be compared without restrictions
            //     println!("x is greater");
            // }
            &self.x
        }
        fn y(&self) -> &T {
            &self.y
        }
}


/* Traits
    - Define shared behavior a particular type has and can share with other types, much like interfaces in other languages
    - Created by `trait TraitName { ... }`
    - Implemented with `impl Trait for Type`
 */
pub trait Summary {
    // pub fn summarize(&self) -> String;

    fn summarize(&self) -> String {
        String::from("This is a default summary!")
    }
}

pub struct NewsArticle {
    headline: String,
    location: String,
    author: String,
    content: String
}

pub struct Tweet {
    username: String,
    content: String,
    reply: String,
    retweet: String
}

impl NewsArticle {
    pub fn new(headline: String, location: String, author: String, content: String) -> Self {
        Self { headline, location, author, content }
    }
}

impl Summary for Tweet {
    fn summarize(&self) -> String {
        format!("{}: {}", self.username, self.content)
    }
}

impl Summary for NewsArticle {
    fn summarize(&self) -> String {
        format!("{} by {} in {}", self.headline, self.author, self.location)
    }
    
}