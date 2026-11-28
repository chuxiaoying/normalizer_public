class String {}
class CanonicalFailure {
    static int validate(String message) {
        throw new RuntimeException(message);
    }
}
