use redb::{ConcurrencyMode, Database, TableDefinition};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
};

const TABLE: TableDefinition<u64, u64> = TableDefinition::new("x");

fn commit(db: &Database, key: u64) {
    let write = db.begin_write().expect("begin writer");
    write.open_table(TABLE).unwrap().insert(key, key).unwrap();
    write.commit().expect("commit writer");
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().expect("database path"));
    let scenario = args.next().expect("scenario");
    let mut builder = Database::builder();
    builder.set_concurrency_mode(ConcurrencyMode::MultiWriterProcess);
    let db = builder.create(&path).expect("create");
    let peer = builder.open(&path).expect("open peer");

    if scenario == "abort" {
        let write = db.begin_write().unwrap();
        write.open_table(TABLE).unwrap().insert(1, 1).unwrap();
        write.abort().unwrap();
    } else if scenario == "panic" || scenario == "panic-peer-commit" {
        let unwound = catch_unwind(AssertUnwindSafe(|| {
            let write = db.begin_write().unwrap();
            write.open_table(TABLE).unwrap().insert(1, 1).unwrap();
            panic!("intentional rollback");
        }));
        assert!(unwound.is_err());
        if scenario == "panic-peer-commit" {
            commit(&peer, 2);
        }
    } else {
        assert_eq!(scenario, "clean");
    }

    commit(&db, 0);
    match peer.begin_write() {
        Ok(txn) => {
            txn.abort().expect("abort peer");
            println!(r#"{{"peer_begin_write":"ok"}}"#);
        }
        Err(e) => println!(r#"{{"peer_begin_write":"error","detail":{:?}}}"#, e.to_string()),
    }
}
