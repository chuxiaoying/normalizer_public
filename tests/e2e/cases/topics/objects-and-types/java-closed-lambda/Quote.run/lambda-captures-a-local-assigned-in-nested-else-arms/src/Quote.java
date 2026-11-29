interface Calculation { int apply(int value); }

class Quote {
    static int run(boolean active, boolean alternate) {
        int offset;
        if (active) {
            offset = 2;
        } else {
            if (alternate) {
                offset = 3;
            } else {
                offset = 3;
            }
        }
        Calculation choose = ignored -> offset;
        return choose.apply(0);
    }
}
