class Order {
    static int total(boolean busy, boolean ready, int x) {
        int chosen = x > 1 && ready && !busy ? 5 : 11;
        return chosen - 5;
    }
}
