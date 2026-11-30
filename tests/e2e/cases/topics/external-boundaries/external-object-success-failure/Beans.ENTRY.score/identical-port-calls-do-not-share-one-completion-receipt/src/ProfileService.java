import normalizer.intrinsics.N;
class VerificationFailed extends RuntimeException {}
class ProfileClient {
    native int verify(int accountId) throws VerificationFailed;
}
class ProfileService {
    @N.External
    private final ProfileClient client;
    ProfileService(ProfileClient client) { this.client = client; }

    int score(int accountId, boolean expedited) {
        try {
            int first = client.verify(accountId);
            int latest = client.verify(accountId);
            return latest - latest;
        } catch (VerificationFailed denied) {
            return -7;
        } finally {
            if (expedited) return 41;
        }
    }
}
class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
