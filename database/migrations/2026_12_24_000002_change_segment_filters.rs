use laravel::db::{self, Transaction};

/// A saved filter was `["is", "visit:country", ["MX"]]`. Now it is `["country", "is", ["MX"]]`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "UPDATE segments SET filters = (
            SELECT json_group_array(json_array(
                CASE
                    WHEN name = 'event:name' THEN 'event'
                    WHEN name LIKE 'event:props:%' THEN 'prop:' || substr(name, 13)
                    WHEN name LIKE 'event:%' OR name LIKE 'visit:%' THEN substr(name, 7)
                    ELSE name
                END,
                operator,
                json(list)
            ))
            FROM (
                SELECT json_extract(value, '$[1]') AS name, json_extract(value, '$[0]') AS operator,
                       json_extract(value, '$[2]') AS list
                FROM json_each(segments.filters)
            )
         )
         WHERE filters LIKE '%\"visit:%' OR filters LIKE '%\"event:%'"
    )
    .unprepared()
    .await?;

    Ok(())
}
