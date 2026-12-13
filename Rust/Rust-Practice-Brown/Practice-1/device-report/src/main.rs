use device_report::Device;
use device_report::{read_label, change_label, trim_label};


fn main() {
    println!("Hello, world!");
    let label = String::from("dev1" );
    let mut d = Device::device(label, device_report::State::Ready);
    d.report();
    let mut label2 = String::from("dev2"); 
    let label3 = String::from("dev3");
    d.rename(&label2);
    d.report();
    // println!("{:?}", label2);
    // read_label(&label);

    // change_label(Some(&mut label2), label3.clone());
    // println!("label2 after change: {:?}", label2);
    // change_label(None, label3);
    // println!("{}", trim_label(&label));
     

}

