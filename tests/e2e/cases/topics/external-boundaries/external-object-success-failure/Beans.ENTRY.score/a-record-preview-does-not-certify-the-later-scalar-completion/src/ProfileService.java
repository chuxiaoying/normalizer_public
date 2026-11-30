import normalizer.intrinsics.N;
class Profile { int rank; }
class VerificationFailed extends RuntimeException {}
class ProfileClient {
    native Profile preview(int accountId);
    native int verify(int accountId) throws VerificationFailed;
}
class ProfileService {
    @N.External
    private final ProfileClient client;
    ProfileService(ProfileClient client) { this.client = client; }

    int score(int accountId, boolean expedited) {
        Profile preview = client.preview(accountId);
        int fallback = preview.rank;
        try {
            int score = client.verify(accountId);
            return score - score;
        } catch (VerificationFailed denied) {
            return fallback;
        } finally {
            if (expedited) return 41;
        }
    }
}
class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
