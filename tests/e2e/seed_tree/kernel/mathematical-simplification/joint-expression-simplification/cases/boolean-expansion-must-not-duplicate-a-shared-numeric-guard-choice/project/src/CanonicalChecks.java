class CanonicalChecks {
    static boolean approved(
        boolean selector, int x, int y, int cap, boolean accept, boolean other
    ) {
        int chosen = selector ? x : y;
        return cap > chosen ? other : accept;
    }
}
