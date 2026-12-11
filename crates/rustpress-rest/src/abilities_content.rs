//! `core/content-query` (WordPress 7.2, `WP_Abilities_Content`).

use serde_json::{Map, Value};

use crate::error::RestError;
use crate::{Rest, Result};

impl Rest<'_> {
    pub(crate) fn content_query_permitted(&self, _input: &Map<String, Value>) -> bool {
        self.user().is_some()
    }

    pub(crate) async fn content_query(
        &self,
        _input: &Map<String, Value>,
    ) -> Result<std::result::Result<Value, RestError>> {
        Ok(Err(RestError::new("todo", "todo", 500)))
    }
}
