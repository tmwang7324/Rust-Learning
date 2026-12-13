/*
    Ownership:
        - each value in Rust has a variable that is its owner
        - there can only be one owner at a time
        - when the owner goes out of scope, the value is dropped
*/
pub fn ownership_example() {
    let s = String::from("hello"); // s is the owner of the string
    let s2 = s; // ownership of the string is moved to s2
    // println!("{}", s); // this would cause a compile-time error because s no longer owns the string
    println!("{}", s2);
}


/*
    Boxes:
        - a box is a smart pointer that allocates data on the heap, for Vec, Strings, and HashMaps
        - Box<T> stores the value of type T on the heap and the box itself on the stack
        - ownership rules apply to boxes as well
    Vectors:
        - Vec<T> is a growable array type on the heap
        - Strings are built from Vec<u8> on the heap
        - 
*/

/* 
  Borrowing:
        - references allow you to borrow a value without taking ownership
        - immutable references: &T, mutable references: &mut T
        - borrow checker => whenever 
        - you can have multiple immutable references or one mutable reference at a time
*/
pub fn concatenate_with_borrow_checker_example() {
    let mut s1 = String::from("Ferris");
    // s1.push_str(" Jr.");
    let s2 = &s1[0..5];
    println!("{}", s2);
    let full = add_suffix(&mut s1);
    println!("{}", full); // would give compile error because s2 is borrowed, which removes s1's mutability
    
    // println!("{}", s1); // this would cause a compile-time error because s1 has been moved to add_suffix
}

pub fn vec_with_borrow_checker_example() {
    let mut v = vec![1, 2, 3];
    // for i in v { // v is moved into the loop 
    //     v.push(*i); // so v can't be here
    // }
    // borrow checker error
    // for i in &mut v { // v is borrowed as immutable
    //     v.push(*i); // can't do this with immutable borrow
    // }
    println!("{:?}", v);
}

fn add_suffix(s: &mut String) -> String {
    s.push_str(" Jr.");
    s.to_string()
}

fn boxes_example() {
    // let b = Box::new(5); // b owns the box containing 5 on the heap
}
    
// 