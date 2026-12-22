//! Conversations waiting to be moved to another project (`harness conversation move`).

use super::*;

/// A conversation waiting to move: the conversation's item and the project it moves to.
#[derive(Debug, PartialEq)]
pub struct PendingMove {
    pub item_id: i64,
    pub project_id: String,
}

/// Records that conversation `item_id` moves to project `project_id`, replacing a move it asked for before.
pub fn add_pending_move(conn: &Connection, item_id: i64, project_id: &str) -> Result<(), String> {
    conn.execute(
        &format!("INSERT OR REPLACE INTO pending_moves VALUES (?1, ?2, {NOW})"),
        params![item_id, project_id],
    )
    .map(drop)
    .map_err(err)
}

/// Every conversation waiting to move, oldest first.
pub fn pending_moves(conn: &Connection) -> Result<Vec<PendingMove>, String> {
    let mut stmt = conn
        .prepare("SELECT item_id, project_id FROM pending_moves ORDER BY created_at, item_id")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PendingMove {
                item_id: r.get(0)?,
                project_id: r.get(1)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Forgets conversation `item_id`'s move, once it is carried out or can no longer be.
pub fn remove_pending_move(conn: &Connection, item_id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM pending_moves WHERE item_id = ?1", [item_id])
        .map(drop)
        .map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_is_kept_until_removed_and_a_second_one_replaces_the_first() {
        let conn = open(":memory:").unwrap();
        add_pending_move(&conn, 7, "a").unwrap();
        add_pending_move(&conn, 7, "b").unwrap();
        add_pending_move(&conn, 9, "a").unwrap();
        let moves = pending_moves(&conn).unwrap();
        assert_eq!(moves.len(), 2);
        assert!(moves.contains(&PendingMove {
            item_id: 7,
            project_id: "b".into()
        }));
        remove_pending_move(&conn, 7).unwrap();
        assert_eq!(
            pending_moves(&conn).unwrap(),
            [PendingMove {
                item_id: 9,
                project_id: "a".into()
            }]
        );
    }
}
