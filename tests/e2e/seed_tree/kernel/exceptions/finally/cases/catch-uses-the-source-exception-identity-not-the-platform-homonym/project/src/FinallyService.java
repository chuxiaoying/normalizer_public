class IllegalArgumentException extends RuntimeException {}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean validationFromOrder) {
        try {
            if (validationFromOrder) throw new IllegalArgumentException();
            throw new java.lang.IllegalArgumentException();
        } catch (IllegalArgumentException orderFailure) {
            return 12;
        } catch (java.lang.IllegalArgumentException platformFailure) {
            return 4;
        }
    }
}
