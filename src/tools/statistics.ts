import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

interface StatisticMetadata {
  statistic_id: string;
  name?: string | null;
  source?: string;
  statistics_unit_of_measurement?: string | null;
  display_unit_of_measurement?: string | null;
  unit_class?: string | null;
  mean_type?: number;
  has_sum?: boolean;
}

const unitsSchema = z
  .record(z.string())
  .optional()
  .describe(
    "Convert results to these units, keyed by unit class, e.g. { energy: 'kWh', temperature: '°C' }. Default is the statistic's display unit",
  );

const durationSchema = () =>
  z.object({
    days: z.number().optional(),
    hours: z.number().optional(),
    minutes: z.number().optional(),
    seconds: z.number().optional(),
    milliseconds: z.number().optional(),
  });

function summarize(meta: StatisticMetadata) {
  return {
    statistic_id: meta.statistic_id,
    name: meta.name ?? null,
    source: meta.source ?? null,
    statistics_unit_of_measurement: meta.statistics_unit_of_measurement ?? null,
    display_unit_of_measurement: meta.display_unit_of_measurement ?? null,
    unit_class: meta.unit_class ?? null,
    mean_type: meta.mean_type ?? 0,
    has_sum: meta.has_sum ?? false,
  };
}

export function registerStatisticsTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "list_statistic_ids",
    "List the long-term statistics HA records via the WebSocket API (recorder/list_statistic_ids): sensors with a state_class plus external statistics such as imported energy data. Each row has statistic_id, name, source ('recorder' for entities, otherwise the integration), statistics_unit_of_measurement (the unit the values are STORED in), display_unit_of_measurement, unit_class, mean_type (0 none, 1 arithmetic, 2 circular) and has_sum. Includes statistics of entities that no longer exist, which is how orphaned data is found.",
    {
      statistic_type: z
        .enum(["mean", "sum"])
        .optional()
        .describe("Only statistics that track a mean (min/max/mean) or a sum (counters, energy)"),
      search: z
        .string()
        .optional()
        .describe("Case-insensitive text to find in the statistic_id or name"),
    },
    async ({ statistic_type, search }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (statistic_type !== undefined) payload.statistic_type = statistic_type;
        const list = ((await ws.command("recorder/list_statistic_ids", payload)) ??
          []) as StatisticMetadata[];
        const needle = search?.toLowerCase();
        const statistics = list
          .filter(
            (m) =>
              !needle ||
              m.statistic_id.toLowerCase().includes(needle) ||
              (m.name ?? "").toLowerCase().includes(needle),
          )
          .map(summarize);
        return ok({ count: statistics.length, statistics });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_statistics_metadata",
    "Get the metadata of specific statistics via the WebSocket API (recorder/get_statistics_metadata): statistic_id, name, source, statistics_unit_of_measurement (stored unit), display_unit_of_measurement, unit_class, mean_type and has_sum. Omit statistic_ids for all of them (same result as list_statistic_ids). Unknown ids are simply left out.",
    {
      statistic_ids: z
        .array(z.string())
        .optional()
        .describe("statistic_ids to look up, e.g. ['sensor.energy_total']"),
    },
    async ({ statistic_ids }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (statistic_ids !== undefined) payload.statistic_ids = statistic_ids;
        const list = ((await ws.command("recorder/get_statistics_metadata", payload)) ??
          []) as StatisticMetadata[];
        const statistics = list.map(summarize);
        return ok({ count: statistics.length, statistics });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_statistics",
    "Get long-term statistics time series for one or more statistic_ids via the WebSocket API (recorder/statistics_during_period) — aggregates HA keeps far longer than state history, e.g. daily energy use over a year. Returns { count, statistics: { <statistic_id>: [rows] } }; rows have start, end (and last_reset) as epoch MILLISECONDS plus the requested types: mean/min/max (measurement sensors), state/sum/change (total and total_increasing sensors such as energy), last_reset. period is the bucket size: '5minute' data only exists for the recorder's purge_keep_days (10 by default), the rest is kept indefinitely. Large ranges with fine periods are big — prefer 'day' or coarser, and restrict types.",
    {
      start_time: z
        .string()
        .describe("ISO 8601 start of the range, e.g. '2026-06-01T00:00:00+02:00'"),
      end_time: z.string().optional().describe("ISO 8601 end of the range (default: now)"),
      statistic_ids: z
        .array(z.string())
        .min(1)
        .describe("statistic_ids to fetch, e.g. ['sensor.energy_total']"),
      period: z
        .enum(["5minute", "hour", "day", "week", "month", "year"])
        .describe("Bucket size of each row"),
      types: z
        .array(z.enum(["change", "last_reset", "max", "mean", "min", "state", "sum"]))
        .optional()
        .describe("Which values to return per row (default: all that apply)"),
      units: unitsSchema,
    },
    async ({ start_time, end_time, statistic_ids, period, types, units }) => {
      try {
        const payload: Record<string, unknown> = { start_time, statistic_ids, period };
        if (end_time !== undefined) payload.end_time = end_time;
        if (types !== undefined) payload.types = types;
        if (units !== undefined) payload.units = units;
        const statistics = ((await ws.command("recorder/statistics_during_period", payload)) ??
          {}) as Record<string, unknown[]>;
        return ok({ count: Object.keys(statistics).length, statistics });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_statistic_summary",
    "Get ONE aggregate (max, mean, min and/or change) of a single statistic over a period via the WebSocket API (recorder/statistic_during_period) — e.g. 'energy used this month' or 'average temperature of the last 24 hours'. Choose the period with at most one of calendar (current or offset hour/day/week/month/year in local time), fixed_period (explicit start/end) or rolling_window (a duration back from now); with none, the whole recorded history is used. 'change' is the increase of a sum-type statistic (energy, counters). Returns { statistic_id, max?, mean?, min?, change? } or found: false for an unknown statistic_id.",
    {
      statistic_id: z.string().describe("The statistic_id, e.g. 'sensor.energy_total'"),
      types: z
        .array(z.enum(["max", "mean", "min", "change"]))
        .optional()
        .describe("Which aggregates to return (default all four)"),
      units: unitsSchema,
      calendar: z
        .object({
          period: z.enum(["hour", "day", "week", "month", "year"]),
          offset: z
            .number()
            .int()
            .optional()
            .describe("Whole periods from the current one; -1 is the previous period"),
          first_weekday: z
            .enum(["mon", "tue", "wed", "thu", "fri", "sat", "sun"])
            .optional()
            .describe("Week start for period 'week' (default mon)"),
        })
        .optional()
        .describe("A calendar period in local time, e.g. { period: 'month', offset: -1 }"),
      fixed_period: z
        .object({
          start_time: z.string().optional().describe("ISO 8601 start; omit for the beginning"),
          end_time: z.string().optional().describe("ISO 8601 end; omit for now"),
        })
        .optional()
        .describe("An explicit time range"),
      rolling_window: z
        .object({
          duration: durationSchema().describe("Window length, e.g. { hours: 24 }"),
          offset: durationSchema()
            .optional()
            .describe("Shift the window, e.g. { days: -7 } for the same window a week ago"),
        })
        .optional()
        .describe("A window of the given length ending now (shifted by offset)"),
    },
    async ({ statistic_id, types, units, calendar, fixed_period, rolling_window }) => {
      try {
        const periods = [calendar, fixed_period, rolling_window].filter((p) => p !== undefined);
        if (periods.length > 1) {
          throw new Error("Provide at most one of 'calendar', 'fixed_period' or 'rolling_window'");
        }
        const payload: Record<string, unknown> = { statistic_id };
        if (types !== undefined) payload.types = types;
        if (units !== undefined) payload.units = units;
        if (calendar !== undefined) payload.calendar = calendar;
        if (fixed_period !== undefined) payload.fixed_period = fixed_period;
        if (rolling_window !== undefined) payload.rolling_window = rolling_window;
        const result = (await ws.command("recorder/statistic_during_period", payload)) as Record<
          string,
          unknown
        > | null;
        if (!result || Object.keys(result).length === 0) {
          return ok({ statistic_id, found: false });
        }
        return ok({ statistic_id, ...result });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "validate_statistics",
    "Check the recorded statistics for problems via the WebSocket API (recorder/validate_statistics) — e.g. a sensor whose unit, mean type or state_class changed since statistics were recorded (issue types units_changed, mean_type_changed, state_class_removed), one the recorder filter stopped or never recorded (entity_no_longer_recorded, entity_not_recorded) or one whose sensor is gone (no_state). Returns { count, issues: { <statistic_id>: [{ type, data }] } } where count is the number of affected statistics; an empty result means all is well. Fix unit problems with update_statistics_metadata or change_statistics_unit, and orphaned ones with clear_statistics.",
    {},
    async () => {
      try {
        const issues = ((await ws.command("recorder/validate_statistics")) ?? {}) as Record<
          string,
          unknown[]
        >;
        return ok({ count: Object.keys(issues).length, issues });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "refresh_statistics_issues",
    "Recompute the statistics problems shown on the Repairs dashboard via the WebSocket API (recorder/update_statistics_issues): the same checks as validate_statistics, but they create or clear the matching repair issues in Home Assistant (see list_repairs). Run it after fixing statistics so stale repair entries disappear.",
    {},
    async () => {
      try {
        await ws.command("recorder/update_statistics_issues");
        return ok({ refreshed: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "clear_statistics",
    "DELETE long-term statistics via the WebSocket API (recorder/clear_statistics), cannot be undone. With no time range ALL rows and the metadata of each statistic_id are removed; with start_time AND end_time only the 5-minute and hourly rows overlapping that range are removed and the metadata is kept. Use it for statistics of deleted entities or to discard bad data; statistics of entities that still exist start recording again from new states. State history is not touched. Waits up to 10 seconds for the recorder to finish. Requires an admin token.",
    {
      statistic_ids: z
        .array(z.string())
        .min(1)
        .describe("statistic_ids to clear, e.g. ['sensor.old_meter']"),
      start_time: z
        .string()
        .optional()
        .describe("ISO 8601 start of the range to clear; requires end_time"),
      end_time: z
        .string()
        .optional()
        .describe("ISO 8601 end of the range to clear; requires start_time"),
    },
    async ({ statistic_ids, start_time, end_time }) => {
      try {
        if ((start_time === undefined) !== (end_time === undefined)) {
          throw new Error("start_time and end_time must be provided together");
        }
        const payload: Record<string, unknown> = { statistic_ids };
        if (start_time !== undefined) payload.start_time = start_time;
        if (end_time !== undefined) payload.end_time = end_time;
        await ws.command("recorder/clear_statistics", payload);
        return ok({ cleared: statistic_ids, ...(start_time ? { start_time, end_time } : {}) });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_statistics_metadata",
    "Change the unit stored for a statistic WITHOUT converting its values, via the WebSocket API (recorder/update_statistics_metadata) — for when the recorded numbers are already correct but labelled with the wrong unit. To rescale existing values to another unit use change_statistics_unit instead. unit_class (e.g. 'energy', 'power', null for none) selects the conversion family; if omitted HA derives it from the unit, and the unit must be valid for the class. Requires an admin token.",
    {
      statistic_id: z.string().describe("The statistic_id to update"),
      unit_of_measurement: z
        .string()
        .nullable()
        .describe("The unit the stored values are in, or null for unitless"),
      unit_class: z
        .string()
        .nullable()
        .optional()
        .describe("Unit conversion class, e.g. 'energy'; null for none. Omit to let HA derive it"),
    },
    async ({ statistic_id, unit_of_measurement, unit_class }) => {
      try {
        const payload: Record<string, unknown> = { statistic_id, unit_of_measurement };
        if (unit_class !== undefined) payload.unit_class = unit_class;
        await ws.command("recorder/update_statistics_metadata", payload);
        return ok({
          statistic_id,
          unit_of_measurement,
          ...(unit_class !== undefined ? { unit_class } : {}),
        });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "change_statistics_unit",
    "Convert all stored values of a statistic from one unit to another via the WebSocket API (recorder/change_statistics_unit), e.g. Wh to kWh, and relabel it. old_unit_of_measurement must equal the statistic's current stored unit (statistics_unit_of_measurement in list_statistic_ids) and the two units must be convertible, otherwise HA errors. Only statistics with source 'recorder' (entity statistics) are converted; a mismatch is skipped by the recorder with a log warning and still reports success. The recorder applies the change in the background after the call returns, and it cannot be undone except by converting back. Requires an admin token.",
    {
      statistic_id: z.string().describe("The statistic_id to convert"),
      old_unit_of_measurement: z
        .string()
        .nullable()
        .describe("The unit the values are currently stored in"),
      new_unit_of_measurement: z.string().nullable().describe("The unit to convert to"),
    },
    async ({ statistic_id, old_unit_of_measurement, new_unit_of_measurement }) => {
      try {
        await ws.command("recorder/change_statistics_unit", {
          statistic_id,
          new_unit_of_measurement,
          old_unit_of_measurement,
        });
        return ok({ statistic_id, old_unit_of_measurement, new_unit_of_measurement, queued: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "import_statistics",
    "Insert or overwrite hourly long-term statistics via the WebSocket API (recorder/import_statistics) — e.g. to backfill energy history from another system. statistic_id is either an entity id ('sensor.x', source must be 'recorder') or an external statistic 'domain:name' (source must equal the domain, e.g. 'my_import:grid'). Each stats row needs 'start' on the hour with a timezone; rows that already exist for the same start are overwritten and the metadata is replaced. Sum-type (energy) rows normally carry state and sum; measurement rows mean/min/max with mean_type 1. The recorder writes in the background after the call returns. Requires an admin token.",
    {
      metadata: z
        .object({
          statistic_id: z
            .string()
            .describe("'sensor.x' for an entity or 'domain:name' for external"),
          source: z.string().describe("'recorder' for entity ids, otherwise the domain of the id"),
          name: z.string().nullable().optional().describe("Display name; null for none"),
          unit_of_measurement: z
            .string()
            .nullable()
            .describe("Unit of the values, null for unitless"),
          has_sum: z.boolean().describe("true if rows carry a sum/state (counters, energy)"),
          mean_type: z
            .union([z.literal(0), z.literal(1), z.literal(2)])
            .optional()
            .describe("0 none (default), 1 arithmetic mean, 2 circular mean (e.g. wind direction)"),
          unit_class: z
            .string()
            .nullable()
            .optional()
            .describe("Unit conversion class, e.g. 'energy'; omit to let HA derive it"),
        })
        .describe("Describes the statistic the rows belong to"),
      stats: z
        .array(
          z.object({
            start: z.string().describe("Hour start, ISO 8601 with timezone, minutes/seconds 0"),
            mean: z.number().optional(),
            min: z.number().optional(),
            max: z.number().optional(),
            last_reset: z.string().nullable().optional().describe("ISO 8601 with timezone"),
            state: z.number().optional(),
            sum: z.number().optional(),
          }),
        )
        .min(1)
        .describe("The hourly rows to write"),
    },
    async ({ metadata, stats }) => {
      try {
        const { statistic_id, source } = metadata;
        const separator = statistic_id.indexOf(":");
        if (separator >= 0) {
          const domain = statistic_id.slice(0, separator);
          if (source !== domain) {
            throw new Error(
              `source must be '${domain}' for the external statistic '${statistic_id}' (got '${source}')`,
            );
          }
        } else if (source !== "recorder") {
          throw new Error(
            `source must be 'recorder' for the entity statistic '${statistic_id}' (got '${source}')`,
          );
        }
        await ws.command("recorder/import_statistics", {
          metadata: { ...metadata, name: metadata.name ?? null },
          stats,
        });
        return ok({ statistic_id, rows: stats.length, queued: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "adjust_sum_statistics",
    "Add a constant to the sum of a statistic from a point in time onwards via the WebSocket API (recorder/adjust_sum_statistics) — the fix for a counter or energy meter that reset or jumped and left a spike or negative step in the totals. Every hourly and 5-minute row at or after start_time gets sum += adjustment. adjustment_unit_of_measurement must be the statistic's stored unit or one convertible to it (null for unitless). The recorder applies it in the background after the call returns. Requires an admin token.",
    {
      statistic_id: z.string().describe("The statistic_id to adjust"),
      start_time: z.string().describe("ISO 8601 time from which the adjustment applies"),
      adjustment: z.number().describe("Amount to add to the sum (negative to subtract)"),
      adjustment_unit_of_measurement: z
        .string()
        .nullable()
        .describe("Unit of 'adjustment'; null for unitless statistics"),
    },
    async ({ statistic_id, start_time, adjustment, adjustment_unit_of_measurement }) => {
      try {
        await ws.command("recorder/adjust_sum_statistics", {
          statistic_id,
          start_time,
          adjustment,
          adjustment_unit_of_measurement,
        });
        return ok({
          statistic_id,
          start_time,
          adjustment,
          adjustment_unit_of_measurement,
          queued: true,
        });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_recorder_entity_options",
    "Check whether the recorder records an entity via the WebSocket API (recorder/entity_options/get): returns { recording_disabled_by } — 'user' when the entity is excluded by the recorder's include/exclude configuration, null when it is recorded. Explains why an entity has no history or statistics. Requires an admin token.",
    { entity_id: z.string().describe("The entity_id to check, e.g. 'sensor.power'") },
    async ({ entity_id }) => {
      try {
        return ok(await ws.command("recorder/entity_options/get", { entity_id }));
      } catch (e) {
        return err(e);
      }
    },
  );
}
