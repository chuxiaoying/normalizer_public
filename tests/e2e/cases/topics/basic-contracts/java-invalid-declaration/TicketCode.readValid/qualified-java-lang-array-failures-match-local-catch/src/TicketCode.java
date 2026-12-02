class TicketCode {
    static int readValid(boolean invalidSize) {
        try {
            if (invalidSize) throw new java.lang.NegativeArraySizeException();
            throw new java.lang.ArrayIndexOutOfBoundsException();
        } catch (java.lang.NegativeArraySizeException e) {
            return 1;
        } catch (java.lang.ArrayIndexOutOfBoundsException e) {
            return 2;
        }
    }
}
