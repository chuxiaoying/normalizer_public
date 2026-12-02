class GuardedResult {
    static boolean pure(boolean urgent, String label) {
        return urgent ? label == "ready" : false;
    }
}
