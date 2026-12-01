fn main() {
    // TODO: Create an array called `a` with at least 100 elements in it.
    // let a = ???
    let mut a: [i32; 100] = [0; 100];
    let mut counter = 2;
    // for i in 0..a.len() {
    //     a[i] = counter;
    //     counter += 1;
    // }
    for item in &mut a {
        *item = counter;
        counter += 1;
    }

    if a.len() >= 100 {
        println!("Wow, that's a big array! {:?}", a);
    } else {
        println!("Meh, I eat arrays like that for breakfast.");
        panic!("Array not big enough, more elements needed");
    }
}
