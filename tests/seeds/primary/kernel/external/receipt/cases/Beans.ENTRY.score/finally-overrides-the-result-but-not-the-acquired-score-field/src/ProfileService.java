import normalizer.intrinsics.N;
class Profile { int score; }
class ProfileClient { native Profile fetch(int accountId); }
class ProfileService {
    @N.External
    private final ProfileClient client;
    ProfileService(ProfileClient client) { this.client = client; }

    int score(int accountId, boolean expedited) {
        Profile received = client.fetch(accountId);
        int serviceScore = received.score;
        try {
            return serviceScore - serviceScore;
        } finally {
            if (expedited) return 41;
        }
    }
}
class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
