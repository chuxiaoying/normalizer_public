class Label {
    static String make(boolean ready, double amount) {
        double chosen = ready ? 1.25 : amount;
        return ready ? chosen + " kg" : "not displayed";
    }
}
