//! The charts of a session's graphs panel, and the range they share, on disk.

use groove_types::{Chart, ChartRange, Error, NewChart, SessionId, Timestamp};

use super::Service;

impl Service {
    pub async fn add_chart(&self, id: &SessionId, new: &NewChart) -> Result<Chart, Error> {
        Ok(self.store.add_chart(id, new, Timestamp::now()).await?)
    }

    pub async fn update_chart(&self, id: &SessionId, chart: &Chart) -> Result<(), Error> {
        Ok(self.store.update_chart(id, chart).await?)
    }

    pub async fn remove_chart(&self, id: &SessionId, chart: i64) -> Result<(), Error> {
        Ok(self.store.remove_chart(id, chart).await?)
    }

    pub async fn set_chart_range(&self, id: &SessionId, range: ChartRange) -> Result<(), Error> {
        Ok(self.store.set_chart_range(id, range).await?)
    }
}
