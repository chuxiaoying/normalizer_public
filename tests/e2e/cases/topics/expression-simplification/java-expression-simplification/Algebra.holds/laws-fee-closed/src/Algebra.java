class Algebra {
    static boolean holds(int paid, int due, int fee) {
        return paid >= due && fee >= 0 && paid + fee <= due;
    }
}
