class Algebra {
    static boolean holds(boolean p, boolean q, boolean r) {
        boolean byPairs = (p & q) | (p & r) | (q & r);
        boolean byClauses = (p | q) & (p | r) & (q | r);
        return byPairs == !byClauses;
    }
}
