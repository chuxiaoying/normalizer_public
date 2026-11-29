class Balance {
    static int addFee(boolean capped) {
        double allocation = capped ? 3000000000.0 : -2.75;
        return (int) allocation;
    }
}
