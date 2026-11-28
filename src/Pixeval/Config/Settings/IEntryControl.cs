using AutoSettingsPage.Models;

namespace Pixeval.Config;

public interface IEntryControl<in TEntry> where TEntry : ISettingsEntry
{
    TEntry Entry { set; }
}
