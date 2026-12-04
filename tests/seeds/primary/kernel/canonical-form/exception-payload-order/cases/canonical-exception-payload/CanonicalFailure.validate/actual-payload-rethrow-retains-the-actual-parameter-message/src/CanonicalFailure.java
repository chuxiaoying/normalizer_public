class CanonicalFailure {
    static int validate(String message) {
        try {
            throw new IllegalArgumentException(message);
        } catch (IllegalArgumentException caught) {
            throw caught;
        }
    }
}
