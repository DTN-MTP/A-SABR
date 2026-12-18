use std::fs::File;
use std::io::{BufRead, BufReader};

use a_sabr::bundle::Bundle;
use a_sabr::choices;
use a_sabr::contact_manager::legacy::evl::EVLManager;
use a_sabr::contact_plan::asabr_file_lexer::parse_from_iter;
use a_sabr::distance::sabr::SABR;
use a_sabr::errors::ASABRError;
use a_sabr::mk_router_from_cp;
use a_sabr::node_manager::NodeManager;
use a_sabr::node_manager::buffer::BufferManager;
use a_sabr::node_manager::none::NoManagement;
use a_sabr::parse_transparent;
use a_sabr::transparent_NM;
use a_sabr::types::{Date, NodeID, TimeInterval};
use generativity::make_guard;

/// Node manager that is either a `BufferManager` ("buffer <capacity>") or `NoManagement` ("none").
struct BufferOrNone(Box<dyn NodeManager>);

transparent_NM!(BufferOrNone);

choices!(
    choice,
    Choice,
    (Void, NoManagement),
    (Buffer, BufferManager)
);

impl TryFrom<&str> for choice::Kinds {
    type Error = ();
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "none" => Ok(Self::Void),
            "buffer" => Ok(Self::Buffer),
            _ => Err(()),
        }
    }
}

impl From<choice::Choice> for BufferOrNone {
    fn from(value: choice::Choice) -> Self {
        BufferOrNone(match value {
            choice::Choice::Void(manager) => Box::new(manager),
            choice::Choice::Buffer(manager) => Box::new(manager),
        })
    }
}

parse_transparent!(BufferOrNone, choice::Choice);

fn main() -> Result<(), ASABRError> {
    let cp = File::open("examples/buffer_management/buffer_rerouting.asabr").unwrap();
    let lines = BufReader::new(cp).lines().map(|l| l.unwrap());

    let contact_plan = parse_from_iter::<BufferOrNone, EVLManager>(lines)?;

    println!(
        "A-SABR CP parsed, found {} nodes (BufferManager or NoManagement) & {} contacts (EVL)",
        contact_plan.vnodes.len() + contact_plan.realnodes.len(),
        contact_plan.contacts.len()
    );

    make_guard!(id);
    let mut router = mk_router_from_cp!(
        id,
        BufferOrNone,
        EVLManager,
        1,
        "SpsnHybridParenting",
        contact_plan,
        Some(10),
        SABR
    )?;

    let src = router.node_id_ref(0.into()).unwrap().internal().unwrap();
    router.set_source(src)?;
    let dest = router.node_id_ref(3.into()).unwrap().routable().unwrap();

    println!("\nB and C have a memory capacity of 1000, A and D are not buffer-limited");

    let bundles = [
        (
            0,
            Bundle {
                priority: 0,
                size: 600,
                expiration: 1000,
            },
        ),
        (
            20,
            Bundle {
                priority: 0,
                size: 600,
                expiration: 1000,
            },
        ),
    ];

    for (i, (date, bundle)) in bundles.iter().enumerate() {
        println!(
            "\nRouting bundle {} (size {}) from A to D at t={}:",
            i + 1,
            bundle.size,
            date
        );

        match router.route(dest, *date, bundle, None)? {
            Some((path_output, _first_hop)) => println!("{}", path_output),
            None => println!("No route found."),
        }
    }

    // === OUTPUT ===
    // A-SABR CP parsed, found 4 nodes (BufferManager or NoManagement) & 4 contacts (EVL)
    //
    // B and C have a memory capacity of 1000, A and D are not buffer-limited
    //
    // Routing bundle 1 (size 600) from A to D at t=0:
    // Route to enode: 3 at t=63 with 2 hop(s):
    // - Reach node enode: 3 at t=63 with 2 hop(s)
    // - Reach node enode: 1 at t=0 with 1 hop(s)
    // - Reach node enode: 0 at t=0 with 0 hop(s)
    //
    //
    // Routing bundle 2 (size 600) from A to D at t=20:
    // Route to enode: 3 at t=83 with 2 hop(s):
    // - Reach node enode: 3 at t=83 with 2 hop(s)
    // - Reach node enode: 2 at t=20 with 1 hop(s)
    // - Reach node enode: 0 at t=20 with 0 hop(s)

    Ok(())
}
