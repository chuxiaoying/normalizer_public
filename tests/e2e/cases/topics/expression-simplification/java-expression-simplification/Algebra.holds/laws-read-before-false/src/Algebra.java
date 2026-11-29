class Algebra {
    static boolean holds(int paid, int due, int fee, int d) {
        int checked = 12 / d;
        return paid >= due && fee >= 0 && paid + fee < due;
    }
}
