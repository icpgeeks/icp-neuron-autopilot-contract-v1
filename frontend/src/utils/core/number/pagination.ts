// Inputs are normalized by the pagination control or list state.
const getPageIndex = (currentPage: number): bigint => BigInt(currentPage) - 1n;
export const getPageStart = (currentPage: number, pageSize: number): bigint => getPageIndex(currentPage) * BigInt(pageSize);
