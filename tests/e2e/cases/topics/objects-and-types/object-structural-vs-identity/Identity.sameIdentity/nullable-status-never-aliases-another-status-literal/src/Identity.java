class Identity {
    static boolean sameIdentity(boolean completed) {
        String status = completed ? "paid" : null;
        return status != "unpaid";
    }
}
