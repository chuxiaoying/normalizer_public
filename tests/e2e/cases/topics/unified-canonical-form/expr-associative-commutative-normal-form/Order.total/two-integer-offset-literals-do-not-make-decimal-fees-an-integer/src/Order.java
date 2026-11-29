class Order {
    static double total(int credits, double fees) {
        int adjustedCredits = credits + 3;
        double adjustedFees = fees + 1;
        return adjustedCredits - adjustedFees;
    }
}
