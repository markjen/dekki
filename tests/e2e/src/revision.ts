/** Require every table-service response to come from the expected revision. */
export function fetchForRevision(revision: string | undefined, fetchImpl = fetch): typeof fetch {
  if (!revision) return fetchImpl;
  return async (input, init) => {
    const response = await fetchImpl(input, init);
    const served = response.headers.get('x-dekki-revision');
    if (served !== revision) {
      await response.body?.cancel();
      throw new Error(`Expected staging revision ${revision}, received ${served ?? 'no revision header'}`);
    }
    return response;
  };
}
