#![allow(unused)]
#![allow(non_snake_case)]  
mod ownership;
mod Strings;
mod error_handling;
mod OOP;
mod lifetimes;
use crate::Strings::String_example;
use crate::error_handling::handling::*;
use core::greet_randomly;
use crate::OOP::{Summary, largest_ele, Point, NewsArticle, Tweet};
use crate::lifetimes::ImportantExcerpt;
// mod error-handling;

fn main() {


    let novel = String::from("Once upon a time.");
    let excerpt = novel.split('.').next().unwrap();
    let imp = ImportantExcerpt { part: excerpt };
    let a = novel;
    // MODULES + CRATES EXAMPLE
    // println!("{}", greet_randomly()); 

    // GENERICS + TRAITS + ERROR HANDLING EXAMPLE
    // println!("{}", read_username_from_file("file.txt").expect("file not found"));
    // println!("{}", largest_ele(&[1, 3, 2]));
    // let a = NewsArticle::new(String::from("hi"), String::from("here"), String::from("me"), String::from("content"));
    // println!("{}", a.summarize());
    

    // SCALARS + OWNERSHIP EXAMPLE
    // let n = "World";
    // println!("{}", greet(n, 5, 10));
    // // scalars();
    // ownership::ownership_example();
    // ownership::concatenate_with_borrow_checker_example();
    // // Strings::String_example();
    // String_example();

}


/* 
    Expressions:
        - an operation that produces a value (2 + 2, x * y, function calls that return a value)
        - no semicolon at the end
        - { } denotes a scoped block of code, and the last expression in the block is the return value


    Functions:
        - function definition: fn name(params (must be typed)) -> return_type {
              // function body, needs to return a value of return_type if specified
              use an expression to return value
          }
 */

fn greet(name: &str, x: i32, y: i32) -> String {
    println!("Hello, {}!", name);


    // w is set to an expression block that calculates x + y and converts it to a string
    let w = {
        let z = (x + y).to_string();
        z
    }; 
    let a = String::from("hi");
    let b = a.clone() + " world"; 
    println!("{} {}", a, b); // a is moved
    w + &name // => String concatenation of w and name. It takes the value of w and appends the borrowed pointer of name
    // w is moved 

}


fn scalars() -> () {
    /* scalars:
        - numbers: 
            unsigned integer: u8, u16, u32, u64, u128
            signed integer: i8, i16, i32, i64, i128
            unsigned integer 32 bit: u32
            signed integer 32 bit: i32
            unsigned integer 64 bit: u64
            signed integer 64 bit: i64
            usize // platform-dependent unsigned integer type, typically used for indexing and memory size calculations (i.e. a[i as usize] = 5)
    
            floating point: f32, f64
            floating point 32 bit: f32
            floating point 64 bit: f64
            - Integer Overflow: occurs when a calculation exceeds the maximum value the type can hold (i.e. u8: 255+1 = 0 when using cargo build --release, panics in debug mode)
                - use wrapping_add, wrapping_sub, etc. to handle overflow safely (see lines 25-26)
                - use checked_add, checked_sub, etc. to handle overflow with Option types (returns None if overflow occurs)
                - use saturating_add, saturating_sub, etc. to handle overflow by clamping to the maximum or minimum value of the type
                - use overflowing_add, overflowing_sub, etc. to handle overflow by returning a tuple with the result and a boolean indicating if overflow occurred
            - Floating Point Precision: occurs when a floating point calculation cannot be represented exactly due to limited precision (i.e. f64: 0.1 + 0.2 != 0.3)
        - boolean: 
            boolean: bool
        - character:
            character: char
        - are copiable (i.e. implement the Copy trait)
        - This means that they can be duplicated simply by dereferenced assignment (see lines 70-72)
    */

    let v: Vec<i32> = vec![1, 2, 3];
    let n_ref = &v[0];
    let n_copy = *n_ref; // valid
    println!("n_copy: {}", n_copy);

    
    let mut x: u32 = 42;
    x = x + 1;
    let y: u8 = 255;
    // let z = y + 1; 
    let z = y.wrapping_add(1); // demonstrates integer overflow handling
    println!("integers + overflow handling x: {}, y: {}, z: {}", x, y, z);
    
    let w = x / 4;
    println!("integer divsion w: {}", w);
    
    let a: bool = true;
    let c: char = 'x';
    control_flow(a, c);

    let x: f32 = 0.2;
    println!("floating point conversion x: {}", x);
    let x = x.to_string();
    println!("numeric conversion x as &str: {}", x);
}

fn compound_types() -> () {
    /*
    compound types:
        - tuples:
            tuple: (type_1, type_2, ...)
            access elements with tuple.0, tuple.1, ...
            - destructure tuples with let (a, b, ...) = tuple (see lines 44-46)
    */
    let tuple: (i32, &str, f64) = (1, "hello", 3.14);
    let (a, b, c) = tuple; // destructure the tuple
    println!("tuple destructuring a: {}, b: {}, c: {}", a, b, c);
    
    /*
    - arrays:
            array: [type; length]
            access elements with array[index]
            - STORED ON THE STACK
            - arrays have fixed length and all elements must have the SAME TYPE
            - arrays can be initialized with the same value for all elements using [value; length] (e.g., [0; 5] creates an array of five zeros)
    */
    let scores: [i32; 5] = [100, 92, 85, 76, 88];
    let mut all_hundreds: [i32; 5] = [100; 5];
    let r = &mut all_hundreds;
    r[1] = 50;


    /* 
        - slices:
            slice: &[type]
            access elements with slice[index]
            - slices are dynamic borrowed views into arrays, not owned data
            - Strings are sliced based on bytes rather than characters. Characters are returned only if the slice is valid UTF-8.
            - slices have a length but no fixed size at compile time
    */    
    let slice = &all_hundreds[1..3];
    println!("slice: {:?}", slice);


    // loops
    let mut counter = 0;
    let result = loop {
        counter += 1;
        if counter == 10 {
            break counter * 2
        }
    };



    // while loop
    let mut i = 0;
    while i < scores.len() {
        println!("score at index {}: {}", i, scores[i]);
        i += 1;
    }
    // for loops

    for i in scores {
        println!("score: {}", i);
    }

    for i in 0..scores.len() {
        println!("score at index {}: {}", i, scores[i]);
    }

    for (index, score) in scores.iter().enumerate() {
        println!("score at index {}: {}", index, score);
    }



}


fn control_flow(a: bool, c: char) -> () {
    if a {
        println!("character is {}", c);
    } else {
        println!("boolean is false");
    }
    // println!("character is {}", c);
}