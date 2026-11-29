class Bound {
    static boolean safe(double amount, double fee) {
        double deduction = -(amount * fee);
        return deduction <= deduction;
    }
}
