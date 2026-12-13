use rand::Rng;

pub fn greet_randomly() -> String {
    let n = rand::thread_rng().gen_range(0..4);
    match n {
       0 => String::from("hello world from core!"),
       1 => String::from("hi from core!"),
       2 => String::from("hey from core!"),
       _ => String::from("yeo from core!"),

    } 
}
