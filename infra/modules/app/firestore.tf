# Firestore single-field index exemptions for the storage adapter (#74).
#
# The database, composite indexes and receipt TTL live in main.tf (#52);
# this file only adds the exemptions the adapter's document layout needs.
# A payload field is exempt when no query filters or orders on it: the
# value is never read by key, only as part of its document.

# The table head's compact state snapshot is a large bytes field, like
# the event payload exempted in main.tf. No query filters or orders on
# it; the head is always read by document ID.
resource "google_firestore_field" "tables_state_exempt" {
  project    = var.project_id
  database   = google_firestore_database.default.name
  collection = "tables"
  field      = "state"

  index_config {}
}

# Keyed-index values (the account table index) are opaque bytes, read
# only by their encoded document ID. No query filters or orders on them.
resource "google_firestore_field" "keyed_entries_value_exempt" {
  project    = var.project_id
  database   = google_firestore_database.default.name
  collection = "keyed_entries"
  field      = "value"

  index_config {}
}
