class Decision {
    static int choose(boolean p, boolean q, boolean r, boolean g, boolean s) {
        return (p ? 11 : (q ? 23 : (((r || g) || s) ? 11 : 37)));
    }
}
