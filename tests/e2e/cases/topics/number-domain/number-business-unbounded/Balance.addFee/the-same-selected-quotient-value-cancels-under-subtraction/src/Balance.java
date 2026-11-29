class Balance {
    static int addFee(boolean estimated, int quoted, int units) {
        int booked = estimated ? quoted : units / 5;
        return booked - booked;
    }
}
