class Balance {
    static double addFee(double balance, double prior) {
        double difference = balance - prior;
        return 0.125 * difference + 0.375 * difference;
    }
}
