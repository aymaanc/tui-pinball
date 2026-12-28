mod coin_op;
mod escapement;
mod gather;
mod low_water;
mod mycelium;
mod signal_box;

use crate::table::Table;

pub const COUNT: usize = 6;

pub fn make(i: usize) -> Box<dyn Table> {
    match i {
        0 => Box::new(low_water::LowWater::default()),
        1 => Box::new(escapement::Escapement::default()),
        2 => Box::new(signal_box::SignalBox::default()),
        3 => Box::new(gather::Gather::default()),
        4 => Box::new(mycelium::Mycelium::default()),
        _ => Box::new(coin_op::CoinOp::default()),
    }
}
