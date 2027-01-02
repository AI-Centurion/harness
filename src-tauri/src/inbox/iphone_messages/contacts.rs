//! The names of the Mac's contacts, by phone number and email address, read from the Contacts app's databases: one in
//! `~/Library/Application Support/AddressBook`, and one for each account under its `Sources` folder. They are opened
//! read-only. A person with no contact keeps their number or address.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

const DATABASE_NAME: &str = "AddressBook-v22.abcddb";
/// A contact's name: their first and last name, else their nickname, else their company.
const NAME: &str = "TRIM(COALESCE(r.ZFIRSTNAME, '') || ' ' || COALESCE(r.ZLASTNAME, '')), COALESCE(r.ZNICKNAME, ''), COALESCE(r.ZORGANIZATION, '')";

#[derive(Default)]
pub struct ContactNames {
    by_number: HashMap<String, String>,
    by_email: HashMap<String, String>,
}

impl ContactNames {
    /// The contacts in the databases under `address_book`; none when they cannot be read.
    pub fn read(address_book: &Path) -> ContactNames {
        let mut names = ContactNames::default();
        for database in databases(address_book) {
            if let Err(e) = names.add_from(&database) {
                eprintln!("Could not read the contacts in {}: {e}", database.display());
            }
        }
        names
    }

    fn add_from(&mut self, database: &Path) -> rusqlite::Result<()> {
        let c = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        let numbers = format!("SELECT p.ZFULLNUMBER, {NAME} FROM ZABCDPHONENUMBER p JOIN ZABCDRECORD r ON r.Z_PK = p.ZOWNER WHERE p.ZFULLNUMBER IS NOT NULL");
        for (number, name) in named_rows(&c, &numbers)? {
            self.by_number.entry(number_key(&number)).or_insert(name);
        }
        let emails = format!("SELECT e.ZADDRESS, {NAME} FROM ZABCDEMAILADDRESS e JOIN ZABCDRECORD r ON r.Z_PK = e.ZOWNER WHERE e.ZADDRESS IS NOT NULL");
        for (email, name) in named_rows(&c, &emails)? {
            self.by_email.entry(email.trim().to_lowercase()).or_insert(name);
        }
        Ok(())
    }

    /// The name of the person with this phone number or email address, as Messages writes it.
    pub fn name_of(&self, handle: &str) -> Option<&str> {
        let found = if handle.contains('@') { self.by_email.get(&handle.trim().to_lowercase()) } else { self.by_number.get(&number_key(handle)) };
        found.map(String::as_str)
    }
}

fn databases(address_book: &Path) -> Vec<PathBuf> {
    let sources = std::fs::read_dir(address_book.join("Sources")).into_iter().flatten().flatten().map(|source| source.path().join(DATABASE_NAME));
    std::iter::once(address_book.join(DATABASE_NAME)).chain(sources).filter(|d| d.exists()).collect()
}

/// Each row's handle and the first name it has that is not empty.
fn named_rows(c: &Connection, sql: &str) -> rusqlite::Result<Vec<(String, String)>> {
    let mut query = c.prepare(sql)?;
    let rows = query.query_map([], |r| Ok((r.get::<_, String>(0)?, [r.get::<_, String>(1)?, r.get(2)?, r.get(3)?])))?;
    let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows.into_iter().filter_map(|(handle, names)| names.into_iter().find(|n| !n.is_empty()).map(|name| (handle, name))).collect())
}

/// The same number written two ways gives the same key: Messages writes `+447700900111`, and a contact may have
/// `07700 900111`. The last nine digits are compared, as the country and trunk prefixes differ.
fn number_key(number: &str) -> String {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    digits[digits.len().saturating_sub(9)..].to_string()
}
