//! The charts of a session's graphs panel, and the one range they share.

use groove_types::{Chart, ChartOrigin, ChartRange, NewChart, SessionId, Timestamp};

use crate::{Error, Result, Store};

type Row = (i64, String, String, String, String, String);

impl Store {
    /// The chart as stored, its id given.
    pub async fn add_chart(&self, id: &SessionId, new: &NewChart, now: Timestamp) -> Result<Chart> {
        let contexts = serde_json::to_string(&new.contexts).unwrap_or_default();
        let (made,): (i64,) = sqlx::query_as(
            "INSERT INTO session_charts
               (session_id, title, unit, promql, contexts, origin, added_at)
             VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(id.as_str())
        .bind(&new.title)
        .bind(&new.unit)
        .bind(&new.promql)
        .bind(contexts)
        .bind(new.origin.name())
        .bind(now.seconds())
        .fetch_one(self.db.pool())
        .await?;
        Ok(Chart {
            id: made,
            title: new.title.clone(),
            unit: new.unit.clone(),
            promql: new.promql.clone(),
            contexts: new.contexts.clone(),
            origin: new.origin,
        })
    }

    /// Its title, unit, query and contexts as `chart` holds them.
    pub async fn update_chart(&self, id: &SessionId, chart: &Chart) -> Result<()> {
        let contexts = serde_json::to_string(&chart.contexts).unwrap_or_default();
        let done = sqlx::query(
            "UPDATE session_charts SET title = ?, unit = ?, promql = ?, contexts = ?
             WHERE session_id = ? AND id = ?",
        )
        .bind(&chart.title)
        .bind(&chart.unit)
        .bind(&chart.promql)
        .bind(contexts)
        .bind(id.as_str())
        .bind(chart.id)
        .execute(self.db.pool())
        .await?;
        if done.rows_affected() == 0 {
            return Err(Error::NotFound {
                what: "chart",
                id: chart.id.to_string(),
            });
        }
        Ok(())
    }

    pub async fn remove_chart(&self, id: &SessionId, chart: i64) -> Result<()> {
        sqlx::query("DELETE FROM session_charts WHERE session_id = ? AND id = ?")
            .bind(id.as_str())
            .bind(chart)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    /// In the order they were added.
    pub async fn charts_of(&self, id: &SessionId) -> Result<Vec<Chart>> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, title, unit, promql, contexts, origin FROM session_charts
             WHERE session_id = ? ORDER BY id",
        )
        .bind(id.as_str())
        .fetch_all(self.db.pool())
        .await?;
        Ok(rows.into_iter().map(chart).collect())
    }

    pub async fn set_chart_range(&self, id: &SessionId, range: ChartRange) -> Result<()> {
        let range = serde_json::to_string(&range).unwrap_or_default();
        sqlx::query(
            "INSERT INTO session_chart_range (session_id, range) VALUES (?, ?)
             ON CONFLICT(session_id) DO UPDATE SET range = excluded.range",
        )
        .bind(id.as_str())
        .bind(range)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    /// The last hour when none was set.
    pub async fn chart_range_of(&self, id: &SessionId) -> Result<ChartRange> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT range FROM session_chart_range WHERE session_id = ?")
                .bind(id.as_str())
                .fetch_optional(self.db.pool())
                .await?;
        let read = row.and_then(|(text,)| serde_json::from_str(&text).ok());
        Ok(read.unwrap_or_default())
    }
}

fn chart((id, title, unit, promql, contexts, origin): Row) -> Chart {
    Chart {
        id,
        title,
        unit,
        promql,
        contexts: serde_json::from_str(&contexts).unwrap_or_default(),
        origin: ChartOrigin::parse(&origin),
    }
}
