class Box {
    int amount;
    Box(int amount) { this.amount = amount; }
}

class Bad extends RuntimeException {}

class Calculator {
    static int checked(boolean bad) {
        if (bad) throw new Bad();
        return 7;
    }

    static Box summarize(boolean g0, boolean g1, boolean g2,
                         boolean b0, boolean b1, boolean b2, boolean b3) {
        return g0 ? new Box(checked(b0))
            : g1 ? new Box(checked(b1))
            : g2 ? new Box(checked(b2))
            : new Box(checked(b3));
    }
}
