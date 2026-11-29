class CanonicalChecks {
    static boolean approved(
        boolean selector, int x, int y, int cap, boolean accept, boolean other, boolean permit
    ) {
        int chosen = selector ? x : y;
        boolean approved = cap > chosen ? other : accept;
        return permit ? approved : false;
    }
}
