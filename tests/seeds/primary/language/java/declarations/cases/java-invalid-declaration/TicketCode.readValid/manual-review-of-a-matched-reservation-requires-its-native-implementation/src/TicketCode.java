class TicketCode {
    static native int manualReview();
    static int readValid(int $quantity, int reserved, boolean $approved, boolean flagged) {
        boolean send = $approved ? flagged : false;
        if ($quantity + 2 == reserved - 1 && $quantity > 2 && send) {
            return manualReview();
        }
        return 0;
    }
}
