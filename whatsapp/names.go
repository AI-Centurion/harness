package main

import (
	"context"

	"go.mau.fi/whatsmeow/types"
)

// address is the one address Harness keeps for a person or group: the phone number's, when WhatsApp has told this
// device which number a hidden ID belongs to.
func (h *helper) address(ctx context.Context, jid types.JID) types.JID {
	jid = jid.ToNonAD()
	if jid.Server == types.HiddenUserServer {
		if phone, err := h.client.Store.LIDs.GetPNForLID(ctx, jid); err == nil && !phone.IsEmpty() {
			return phone.ToNonAD()
		}
	}
	return jid
}

func (h *helper) ownAddress() string { return h.client.Store.ID.ToNonAD().String() }

// person gives the address's name: as saved on the phone, else the one they chose themselves, else their number.
func (h *helper) person(ctx context.Context, jid types.JID, chosen string) person {
	contact, _ := h.client.Store.Contacts.GetContact(ctx, jid)
	for _, name := range []string{contact.FullName, contact.FirstName, contact.BusinessName, chosen, contact.PushName} {
		if name != "" {
			return person{Address: jid.String(), Name: name}
		}
	}
	return person{Address: jid.String(), Name: placeholderName(jid), Placeholder: true}
}

func placeholderName(jid types.JID) string {
	if jid.Server == types.DefaultUserServer {
		return "+" + jid.User
	}
	return "Unknown number"
}

func (h *helper) emitPerson(ctx context.Context, jid types.JID, chosen string) {
	emit(event{Type: "update", People: []person{h.person(ctx, h.address(ctx, jid), chosen)}})
}

// emitNames passes on every contact's and group's name.
func (h *helper) emitNames(ctx context.Context) {
	u := event{Type: "update"}
	if contacts, err := h.client.Store.Contacts.GetAllContacts(ctx); err == nil {
		for jid := range contacts {
			u.People = append(u.People, h.person(ctx, h.address(ctx, jid), contacts[jid].PushName))
		}
	}
	if groups, err := h.client.GetJoinedGroups(ctx); err == nil {
		for _, g := range groups {
			u.Conversations = append(u.Conversations, conversation{Address: g.JID.String(), Name: g.GroupName.Name, Group: true})
		}
	}
	emitUpdate(u)
}
