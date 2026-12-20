use company_game::Contract;
fn main() {
    let c = Contract::default();
    println!(
        "DEATH IS COMPANY PROPERTY | contract {:?} | salvage nodes {} | soup cost {} credits",
        c.state,
        c.arena.salvage_count(),
        c.soup_cost
    );
}
