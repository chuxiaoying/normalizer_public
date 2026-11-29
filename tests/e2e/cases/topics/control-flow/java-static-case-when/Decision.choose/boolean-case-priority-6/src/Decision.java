class Decision {
    static int choose(boolean p, boolean q, boolean r, boolean g, boolean s, boolean t) {
        return (p ? 11 : (q ? 23 : ((((r || g) || s) || t) ? 11 : 37)));
    }
}
