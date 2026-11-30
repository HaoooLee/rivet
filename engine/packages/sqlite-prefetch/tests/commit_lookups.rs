#![cfg(feature = "harness")]

use sqlite_prefetch::harness::{Harness, server::Strategy};

#[test]
fn overflow_updates_bound_commit_lookups() {
	// One update fits the 4,096-row cache, the other revisits chains it has evicted.
	for updated in [4_000, 5_000] {
		let mut db = Harness::new(Strategy::Library);
		db.exec("CREATE TABLE blobs (id INTEGER PRIMARY KEY, data BLOB)");
		for _ in 0..52 {
			db.exec(
				"WITH RECURSIVE n(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM n WHERE i<100)
				 INSERT INTO blobs(data) SELECT CAST(hex(zeroblob(4096)) AS BLOB) FROM n",
			);
		}

		let before = db.snapshot();
		db.exec(&format!(
			"UPDATE blobs SET data=zeroblob(8192) WHERE id <= {updated}"
		));
		let after = db.snapshot();
		let lookups = after.commit_lookups - before.commit_lookups;
		assert!(lookups < 128, "{updated} updated: {lookups} commit lookups");
		if updated == 4_000 {
			assert_eq!(
				after.rows_deleted, before.rows_deleted,
				"fitting update purged rows"
			);
		}
		db.reopen();
		let (matching_rows, _) = db.query(&format!(
			"SELECT id FROM blobs WHERE data = CASE WHEN id <= {updated}
			 THEN zeroblob(8192) ELSE CAST(hex(zeroblob(4096)) AS BLOB) END"
		));
		assert_eq!(matching_rows, 5_200);
		db.leak_check("overflow update");
	}
}
