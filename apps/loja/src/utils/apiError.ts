import { StoreApiError } from "../services/api";
import { m } from "../paraglide/messages";

function errorObject(value: unknown): Record<string, unknown> | null {
  return value && typeof value === "object" ? (value as Record<string, unknown>) : null;
}

function stringMap(value: unknown): Record<string, string> | null {
  const record = errorObject(value);
  if (!record) return null;
  const entries = Object.entries(record);
  return entries.every(([, message]) => typeof message === "string")
    ? (record as Record<string, string>)
    : null;
}

function apiErrorBody(error: StoreApiError): Record<string, unknown> | null {
  return errorObject(error.data);
}

export function getApiErrorMessage(error: unknown, fallback: string): string {
  if (error instanceof StoreApiError) {
    const body = apiErrorBody(error);
    const fields = stringMap(body?.errors);
    if (fields && Object.keys(fields).length > 0) {
      return Object.entries(fields)
        .map(([field, message]) => `${field}: ${message}`)
        .join("; ");
    }
    if (typeof body?.message === "string") return body.message;
    return fallback;
  }
  if (error instanceof TypeError) {
    return m.store_api_connection_failed();
  }
  if (error instanceof Error && error.message) return error.message;
  return fallback;
}

export function getFieldErrors(error: unknown): Record<string, string> | null {
  if (!(error instanceof StoreApiError)) return null;
  const body = apiErrorBody(error);
  const fields = stringMap(body?.errors);
  return fields && Object.keys(fields).length > 0 ? fields : null;
}
