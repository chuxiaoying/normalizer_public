class Catalog {
    static int price(boolean invalid) {
        try {
            if (invalid) throw new IllegalStateException("invalid");
            return 7;
        } catch (java.lang.IllegalStateException state) {
            return 4;
        }
    }
}
