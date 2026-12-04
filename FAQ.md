# FAQ

This document contains frequently asked questions about ICP Neuron Autopilot.
It is a living document and may be updated as new questions arise.

## General Information

### What is ICP Neuron Autopilot?

ICP Neuron Autopilot helps maximize your NNS voting rewards. It provides a fallback for proposals your neurons have not voted on and prevents your neurons' voting power from declining due to inactivity. ICP Neuron Autopilot is deployed through the GeekFactory Smart Contract Hub as a separate contract instance. Each deployment runs in its own canister and is issued a certificate with a fixed expiration timestamp.

### Does the contract have access to my ICP?

No. The hotkey you add lets the contract vote and read neuron information. It cannot withdraw your ICP or change your neuron's dissolve delay.

### Does the contract guarantee voting rewards?

No. The contract helps avoid missing votes, but it cannot guarantee that every vote or following confirmation will succeed. Rewards depend on NNS rules and your neurons' eligibility.

## Deploying and Activating a Contract

### How do I deploy a contract?

To deploy a contract, select a template from the Hub and follow the deployment flow.

Before continuing, you're expected to review the template's settings, license, terms of use, and especially the contract code — since only the code defines how the contract will behave on-chain.

Each deployment requires a one-time ICP payment using your OISY wallet. This amount is converted into cycles required for the deployment operation and funding the contract canister.

Once confirmed, the Hub:

- Creates a new canister
- Deploys the code from the selected template
- Funds the canister with the cycle amount specified in the template
- Issues a certificate with an expiration timestamp specified in the template
- Provides a link to a contract canister and activation instructions

After deployment, the contract runs as an independent canister on the Internet Computer, separate from the Hub and governed entirely by its own code.

### How much does it cost to deploy a contract?

The deployment cost is calculated in ICP and depends on the current ICP-to-cycles conversion rate. The amount covers:

- Contract canister creation and deployment costs
- Funding the canister with the cycle amount specified in the selected template

The exact amount is shown before deployment. All payments are handled via OISY wallet during the deployment process.

### How do I activate a contract?

After deployment, the Hub provides an activation instruction with a unique activation code.

To activate the contract:

1. Open the deployed contract
2. Log in to the contract
3. Enter the activation code

This assigns ownership of the contract to you.

### Why do I need to activate the contract?

On the Internet Computer, Internet Identity generates a unique principal for each canister. Because of this, the contract cannot automatically know who deployed it. Activation is the process of claiming the contract using the activation code provided by the Hub. It links your identity to the deployed contract and assigns ownership to you.

## Connecting Neurons

### How do I connect my neurons?

1. Copy the contract's canister ID from the **Connect Neurons** section on the main page.
2. Add this canister ID as a hotkey to each neuron using the wallet or application you use to manage it.
3. Return to the contract page and click **Find Neurons**.
4. Click **Connect** beside each neuron you want the contract to manage and confirm.

### Why can't I find my neuron?

Check that you added the correct contract canister ID as a hotkey. Neurons you have already connected or blocked will not appear in the search results. Empty neurons may also be missing from the results.

### What happens if I block a neuron?

It is hidden from future searches. To make it appear again, go to **Neurons** → **View Blocked Neurons** and click **Unblock**.

## Voting and Following

### How does fallback voting work?

The contract periodically checks for proposals your neurons have not voted on. When less than 24 hours remain to vote, it attempts to cast your chosen fallback vote.

**Next Run** on the contract's main page shows the upcoming run. Click **Run Manually** to check proposals immediately. A manual run can update the next scheduled time.

### How does the contract choose Yes or No?

You choose the fallback vote in **Settings**. It is No by default and applies to all the neurons you connect, across all proposal topics. The contract does not assess individual proposals.

### Can I still vote manually and follow other neurons?

Yes. The contract skips proposals your neuron has already voted on. A fallback can be cast before your followees vote, so choose it carefully: once a vote is cast, it cannot be changed.

### Why do I see a warning about following?

Some proposal topics have no followees configured for that neuron. This can leave more proposals for fallback voting and increase cycle costs. Review the neuron's following settings in NNS. After making changes, return to the contract page and click **Refresh**.

### What does Confirm following mean?

Following confirmations help prevent your neurons' voting power from declining due to inactivity.

### How do I stop using the contract?

Open **Neurons** and click **Disconnect** for an individual neuron, or **Disconnect All** for all of them. To revoke the contract's access completely, remove its hotkey from each neuron in NNS. Votes already cast cannot be undone.

### Where can I see what the contract has done?

Open **Runs** to see reports from the latest 60 finished runs. Click **View Report** for votes, following confirmations, and any errors or unconfirmed results. Only the contract owner can view these reports.

A report showing a successful vote confirms that the vote was accepted. It does not confirm that rewards were earned.

## Cycles

### Why do cycles matter?

Each contract instance runs as a standalone canister on the Internet Computer and requires cycles to operate.

How much it uses depends on the number of neurons, proposals, and fallback votes needed.

Check the balance in **Status** and top up when needed. The interface warns you when cycles are low, but you are responsible for keeping the contract funded.

<a id="top-up"></a>

### How to top up the contract

The contract does not include a built-in interface for topping up cycles.
To top up the contract, you need to send additional cycles to the contract canister using an external tool that supports cycle transfers. One commonly used option is [ICPTopUp](https://icptopup.com), but any compatible wallet or developer tool can be used.

### What happens if the contract is not topped up?

If the contract's cycle balance becomes too low, it will eventually stop processing new requests.

If cycles are not added in time and the balance continues to drop, the contract may stop functioning entirely and lose its internal state.

Your neurons remain in NNS under your control. Topping up the contract cannot recover missed voting opportunities or data already lost.

## Security and Control

<a id="validation"></a>

### How to validate a contract on the Hub?

Copy the full URL of the contract (e.g. https://[canisterID].icp0.io) and open the GeekFactory Hub.

Go to the Validate Contract section, paste the URL, and run the check.

You'll see a summary showing whether the contract was deployed via the Hub, which template was used, and whether the certificate is still valid.

### Does validation guarantee the contract is safe?

No. Validation is not a security audit. It only checks surface-level metadata — it shows that the contract was deployed through the Hub, from a listed template, and whether its certificate is still valid.

This is useful for detecting fakes, expired contracts, or deployments from blocked templates. But it does not prove that the contract is safe or bug-free.

<a id="upgrade"></a>

### How do I upgrade the contract?

Updates are optional. To install a new version, click **Enable Upgrade Mode** under **Settings** → **Danger Zone**, then continue in the GeekFactory Hub.

Enabling upgrade mode does not install an update automatically.

<a id="contract-certificate"></a>

### How long is the certificate valid?

The standard certificate is valid for 100 years from deployment. A successful upgrade replaces it with a new certificate.

### What are the risks of installing an update?

An update changes the code that acts on behalf of your neurons. It could use hotkey permissions to cast unwanted votes or submit proposals, which can cost ICP in fees if rejected. Review the version you intend to install before confirming the update.

<a id="risks"></a>

### What are the risks of using the contract?

Fallback voting can cast a vote you would not have chosen for a particular proposal. Bugs, network failures, insufficient cycles, or changes to NNS may cause missed votes and following confirmations.

You are responsible for keeping the contract funded, deciding whether to install future updates, and arranging any recovery.

These examples do not cover all possible risks. Read the [contract description](README.md), [Terms of Use](TERMS.md), and source code before use. The deployed contract code defines its behavior.
